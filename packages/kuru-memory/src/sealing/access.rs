//! The owner resolves an identity before starting its database. The
//! ordinary path has neither a credential lookup nor an additional frame.
use std::{fmt, path::Path, sync::Arc};

use anyhow::Result;
use kuru_platform::secret::{NativeSecretAccount, NativeSecretRecord};
use zeroize::Zeroizing;

use super::{Descriptor, DirectoryKey, KeyRefusal, Keys, Values, for_new_seal};

#[derive(Clone, Default)]
pub(crate) struct Access {
    pub(crate) seal_new: bool,
    // A backup inspection retains the issuing owner’s exact checked values.
    pub(super) image: Option<Values>,
    pub(crate) recovery: Option<Arc<Zeroizing<String>>>,
    #[cfg(test)]
    pub(super) provider: Option<Arc<dyn Keys>>,
}

impl fmt::Debug for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Access")
            .field("seal_new", &self.seal_new)
            .finish_non_exhaustive()
    }
}

impl crate::store::OpenOptions {
    /// Only the selected project or backup may consume this explicit input.
    /// Never enroll it in the native credential store.
    pub fn recover_with(&mut self, key: String) -> Result<()> {
        let key = Zeroizing::new(key);
        crate::store::project_directory(&self.data_dir, &self.project_scope)?;
        DirectoryKey::from_recovery(&key)?;
        self.sealing.seal_new = false;
        self.sealing.recovery = Some(Arc::new(key));
        Ok(())
    }

    /// Apply a user-selected creation policy. An existing project needs no
    /// enrollment, even when plaintext. The owner decides again under lock.
    pub async fn request_sealed_creation(
        &mut self,
        present: Option<super::RecoveryPresentation>,
    ) -> Result<()> {
        crate::store::project_directory(&self.data_dir, &self.project_scope)?;
        anyhow::ensure!(
            !self.read_only && self.sealing.recovery.is_none(),
            "sealing applies only to new project memory"
        );
        self.sealing.seal_new = true;
        if present.is_some() {
            let (data, scope) = (self.data_dir.clone(), self.project_scope.clone());
            let exists = tokio::task::spawn_blocking(move || {
                crate::store::MemoryStore::exists(&data, &scope)
            })
            .await??;
            if !exists {
                self.sealing.enroll(&self.data_dir, present).await?;
            }
        }
        Ok(())
    }
}

impl Access {
    fn keys(&self) -> super::Result<&dyn Keys> {
        #[cfg(test)]
        {
            self.provider.as_deref().ok_or(KeyRefusal::Unavailable)
        }
        #[cfg(not(test))]
        {
            #[cfg(feature = "test-support")]
            if super::fixture::enabled() {
                return Ok(&super::fixture::KEYS);
            }
            Ok(&kuru_platform::secret::NativeMemoryKeys)
        }
    }

    /// The starter handles first-use presentation separately. The owner
    /// never initiates an interactive prompt or enrolls a recovery input.
    pub(crate) async fn for_creation(&self, path: &Path) -> Result<Option<DirectoryKey>> {
        if !self.seal_new {
            return Ok(None);
        }
        Ok(Some(self.enroll(path, None).await?))
    }

    pub(crate) async fn enroll(
        &self,
        path: &Path,
        presentation: Option<super::RecoveryPresentation>,
    ) -> Result<DirectoryKey> {
        anyhow::ensure!(
            self.recovery.is_none(),
            "recovery requires an existing sealed store"
        );
        let path = path.to_owned();
        let data = tokio::task::spawn_blocking(move || crate::files::directory(&path)).await??;
        Ok(for_new_seal(Arc::new(data), self.clone(), presentation).await?)
    }

    pub(crate) fn image(values: Values) -> Self {
        Self {
            image: Some(values),
            ..Self::default()
        }
    }

    pub(crate) fn plain(&self) -> Result<()> {
        anyhow::ensure!(self.recovery.is_none(), KeyRefusal::NotSealed);
        anyhow::ensure!(
            self.image.as_ref().is_none_or(|v| !v.sealed()),
            KeyRefusal::Changed
        );
        Ok(())
    }

    pub(crate) async fn open(
        &self,
        descriptor: &Descriptor,
        instance: &str,
        scope: &str,
    ) -> Result<Values> {
        descriptor.check()?;
        if let Some(values) = &self.image {
            values.admits(descriptor, instance, scope)?;
            return Ok(values.for_image());
        }
        let (access, descriptor) = (self.clone(), descriptor.clone());
        let (instance, scope) = (instance.to_owned(), scope.to_owned());
        tokio::task::spawn_blocking(move || {
            let key = descriptor
                .directory
                .resolve(&access, access.recovery.as_deref().cloned())?;
            descriptor.unlock(&key, &instance, &scope)
        })
        .await
        .map_err(|_| KeyRefusal::Unavailable)?
    }
}

impl Keys for Access {
    fn read(&self, account: &NativeSecretAccount) -> super::Result<NativeSecretRecord> {
        self.keys()?.read(account)
    }

    fn install(
        &self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> super::Result<()> {
        self.keys()?.install(account, record)
    }
}
