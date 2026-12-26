//! Only the checked authentication directory selects an account. A copied
//! marker cannot request an item from a different directory or another service.
use anyhow::{Result, ensure};
#[cfg(any(not(test), feature = "test-support"))]
use kuru_platform::secret::{NativeSecretError, NativeSecretErrorKind};
use kuru_platform::{
    fs::FileIdentity,
    secret::{NativeSecretAccount, NativeSecretStore},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{CredentialIssue as Issue, Record};
use crate::native_vault::{AccessFailure, Changing, Generation, ItemError, Vault};

#[derive(Clone, Copy)]
pub(super) enum Host {
    // Absent from test builds, so no fixture can reach a real sign-in.
    #[cfg(not(any(test, feature = "test-support")))]
    System,
    #[cfg(feature = "test-support")]
    Fixture,
    #[cfg(any(test, feature = "test-support"))]
    Absent,
    #[cfg(any(test, feature = "test-support"))]
    Refuse(Issue),
    #[cfg(feature = "test-support")]
    Stop(&'static str),
}

impl Host {
    pub(super) fn current() -> Self {
        #[cfg(any(test, feature = "test-support"))]
        return Self::Absent;
        #[cfg(not(any(test, feature = "test-support")))]
        Self::System
    }

    #[cfg(feature = "test-support")]
    pub(super) fn loopback() -> Result<Self> {
        // Selected only after verifying the test issuer is on loopback.
        Ok(
            match std::env::var_os("KURU_TEST_CHATGPT_STORAGE")
                .as_deref()
                .and_then(std::ffi::OsStr::to_str)
            {
                None | Some("file") => Self::Absent,
                Some("native") => Self::Fixture,
                Some("locked") => Self::Refuse(Issue::Locked),
                Some("denied") => Self::Refuse(Issue::Denied),
                Some("unavailable") => Self::Refuse(Issue::Unavailable),
                Some("stop-before-write") => Self::Stop("before-write"),
                Some("stop-before-marker") => Self::Stop("before-marker"),
                Some("stop-during-marker") => Self::Stop("during-marker"),
                Some("stop-after-marker") => Self::Stop("after-marker"),
                _ => anyhow::bail!("invalid synthetic credential fixture"),
            },
        )
    }

    #[cfg(feature = "test-support")]
    pub(super) fn checkpoint(self, phase: &str) {
        if matches!(self, Self::Stop(point) if phase == point) {
            // Exercise process loss, including OS lease release, in a child.
            std::process::exit(91);
        }
    }

    pub(super) fn open(self) -> Result<Option<NativeSecretStore>> {
        match self {
            #[cfg(not(any(test, feature = "test-support")))]
            Self::System => NativeSecretStore::subscription().map_err(refusal),
            #[cfg(feature = "test-support")]
            Self::Fixture | Self::Stop(_) => {
                NativeSecretStore::subscription_fixture().map_err(refusal)
            }
            #[cfg(any(test, feature = "test-support"))]
            Self::Absent => Ok(None),
            #[cfg(any(test, feature = "test-support"))]
            Self::Refuse(issue) => Err(issue.into()),
        }
    }
}

#[cfg(any(not(test), feature = "test-support"))]
fn refusal(error: NativeSecretError) -> anyhow::Error {
    match error.kind() {
        NativeSecretErrorKind::Locked => Issue::Locked,
        NativeSecretErrorKind::Denied => Issue::Denied,
        _ => Issue::Unavailable,
    }
    .into()
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Marker {
    schema_version: u32,
    directory: [u8; 24],
    native: [u8; 32],
}

impl Marker {
    pub(super) fn new(directory: FileIdentity, origin: &Record) -> Self {
        let directory = directory.to_persistent_bytes();
        let native = Sha256::new()
            .chain_update(b"kuru.chatgpt.binding.v1\0")
            .chain_update(directory)
            .chain_update(&origin.revision)
            .finalize()
            .into();
        Self {
            schema_version: 2,
            directory,
            native,
        }
    }

    pub(super) fn binds(self, directory: FileIdentity) -> Result<bool> {
        ensure!(self.schema_version == 2, Issue::Invalid);
        Ok(self.directory == directory.to_persistent_bytes())
    }

    fn vault(self, store: NativeSecretStore) -> Vault {
        let seed = Sha256::new()
            .chain_update(b"kuru.chatgpt.account.v1\0")
            .chain_update(self.directory)
            .chain_update(self.native)
            .finalize()
            .into();
        Vault::new(store, NativeSecretAccount::from_digest(seed), seed)
    }

    pub(super) fn open(self, host: Host, repair: bool) -> Result<(Bound, Record)> {
        // A published marker rules out all private-file fallback, even
        // when no desktop service can currently be discovered.
        let mut vault = self.vault(host.open()?.ok_or(Issue::Unavailable)?);
        let (generation, record) = read(&mut vault, repair)?.ok_or(Issue::Missing)?;
        Ok((Bound { vault, generation }, record))
    }

    pub(super) fn stage(self, store: NativeSecretStore, original: &Record) -> Result<Bound> {
        let mut vault = self.vault(store);
        // The original revision is stable until marker publication. A
        // previous interrupted attempt can have finished this exact write.
        let generation = if let Some((generation, found)) = read(&mut vault, true)? {
            ensure!(found == *original, Issue::Changed);
            generation
        } else {
            vault.create(original.encode()?).map_err(classify)?
        };
        let (found, observed) = read(&mut vault, false)?.ok_or(Issue::Missing)?;
        ensure!(found == generation && observed == *original, Issue::Changed);
        Ok(Bound { vault, generation })
    }
}

pub(super) struct Bound {
    vault: Vault,
    generation: Generation,
}

impl Bound {
    #[cfg(feature = "test-support")]
    pub(super) fn retire_fixture(mut self) -> Result<()> {
        self.vault.delete(self.generation).map_err(classify)?;
        ensure!(
            self.vault.read_checked(false).map_err(classify)?.is_none(),
            Issue::Changed
        );
        Ok(())
    }

    pub(super) fn replace(&mut self, next: &Record) -> Result<()> {
        let generation = self
            .vault
            .replace(self.generation, next.encode()?)
            .map_err(classify)?;
        let (seen, record) = read(&mut self.vault, false)?.ok_or(Issue::Missing)?;
        ensure!(seen == generation && record == *next, Issue::Changed);
        self.generation = generation;
        Ok(())
    }
}

fn read(vault: &mut Vault, repair: bool) -> Result<Option<(Generation, Record)>> {
    let Some(value) = vault.read_checked(repair).map_err(classify)? else {
        return Ok(None);
    };
    let record = Record::decode(value.secret()).map_err(|_| Issue::Invalid)?;
    Ok(Some((value.generation(), record)))
}

fn classify(error: anyhow::Error) -> Issue {
    if error.is::<Changing>() {
        return Issue::Changed;
    }
    match error
        .downcast_ref::<AccessFailure>()
        .map(|failure| failure.kind)
    {
        Some(ItemError::Denied) => Issue::Denied,
        Some(ItemError::Locked) => Issue::Locked,
        Some(ItemError::Unavailable) => Issue::Unavailable,
        Some(ItemError::Missing) => Issue::Missing,
        Some(ItemError::Stale) => Issue::Changed,
        Some(ItemError::Corrupt) | None => Issue::Invalid,
    }
}
