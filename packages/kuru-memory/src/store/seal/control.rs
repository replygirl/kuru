//! The named active directory is the publication decision. Only the exact
//! two directory identities in this operation can participate in recovery.
use super::*;

pub(super) type Physical = [u8; 24];

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::store) struct Intent {
    pub operation: Uuid,
    pub original: Physical,
    pub stage: Physical,
    pub instance: String,
    pub protected: Option<[u8; 32]>,
    // Written only after authenticating the published owner and the original.
    // A failed recursive removal can leave the old identity marker absent.
    pub retiring: bool,
}

pub(super) struct Paths {
    pub active: PathBuf,
    pub stage: PathBuf,
    pub prior: PathBuf,
}

impl Paths {
    pub(super) fn new(active: &Path, operation: Uuid) -> Result<Self> {
        let name = files::name(active)?
            .to_str()
            .context("invalid storage name")?;
        Ok(Self {
            active: active.to_owned(),
            stage: active.with_file_name(format!("{name}.sealing-{operation}")),
            prior: active.with_file_name(format!("{name}.plain-{operation}")),
        })
    }
}

pub(super) fn physical(path: &Path) -> Result<Option<Physical>> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(Some(files::directory(path)?.identity().to_bytes())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(super) async fn lease(
    options: &OpenOptions,
    path: &Path,
    id: Physical,
) -> Result<LifecycleLease> {
    ensure!(physical(path)? == Some(id), INCOMPLETE);
    let lifecycle = cfg!(windows).then(|| options.data_dir.join("memory/lifecycles"));
    let lease = Server::quiescence_at(path, lifecycle.as_deref(), timeout(options)).await?;
    ensure!(lease.directory.identity().to_bytes() == id, INCOMPLETE);
    Ok(lease)
}

impl Intent {
    pub(in crate::store) fn check(&self) -> Result<()> {
        ensure!(
            !self.operation.is_nil()
                && self.original[..8] == self.stage[..8]
                && self.original != self.stage
                && Uuid::parse_str(&self.instance)?.to_string() == self.instance
                && (!self.retiring || self.protected.is_some()),
            INCOMPLETE
        );
        Ok(())
    }

    // Keep the serialized intent byte-for-byte intact for conditional
    // replacement. Resolve only the keys used to inspect and lease siblings.
    fn current_ids(&self, active: &Path) -> Result<(Physical, Physical)> {
        // blocking-review: Read the current volume from the checked memory parent before binding the two sibling objects.
        let parent = files::directory(active.parent().context(INCOMPLETE)?)?.identity();
        let source = parent
            .current_child_key(self.original)
            .context(INCOMPLETE)?;
        let stage = parent.current_child_key(self.stage).context(INCOMPLETE)?;
        ensure!(source != stage, INCOMPLETE);
        Ok((source, stage))
    }

    fn verify(&self, path: &Path, scope: &str, sealed: bool) -> Result<()> {
        checked_activation(path, scope)?;
        let (instance, protection) = crate::server::protection(path, scope)?;
        ensure!(instance == self.instance, INCOMPLETE);
        if sealed {
            ensure!(
                protection.is_some() && protection == self.protected,
                INCOMPLETE
            );
        } else {
            ensure!(protection.is_none(), INCOMPLETE);
        }
        Ok(())
    }

    pub(super) fn verify_stage(&self, path: &Path, scope: &str) -> Result<()> {
        self.verify(path, scope, true)
    }

    pub(in crate::store) fn inspect(&self, data: &Path, scope: &str) -> Result<SealStatus> {
        self.check()?;
        let paths = Paths::new(&project_directory(data, scope)?, self.operation)?;
        let (original_id, stage_id) = self.current_ids(&paths.active)?;
        let active = physical(&paths.active)?;
        let stage = physical(&paths.stage)?;
        let prior = physical(&paths.prior)?;
        if active == Some(stage_id) {
            ensure!(
                stage.is_none()
                    && (prior == Some(original_id) || (prior.is_none() && self.retiring)),
                INCOMPLETE
            );
            self.verify(&paths.active, scope, true)?;
            if !self.retiring {
                self.verify(&paths.prior, scope, false)?;
            }
            return Ok(SealStatus::CleanupRequired);
        }
        ensure!(
            !self.retiring && stage.is_none_or(|id| id == stage_id),
            INCOMPLETE
        );
        let source = if active == Some(original_id) && prior.is_none() {
            &paths.active
        } else {
            ensure!(
                active.is_none() && prior == Some(original_id) && self.protected.is_some(),
                INCOMPLETE
            );
            &paths.prior
        };
        self.verify(source, scope, false)?;
        Ok(SealStatus::OriginalRetained)
    }

    pub(super) fn ensure(&self, options: &OpenOptions, status: SealStatus) -> Result<()> {
        let scope = &options.project_scope;
        ensure!(
            purge::open_control(&options.data_dir, scope)?.as_ref() == Some(self)
                && self.inspect(&options.data_dir, scope)? == status,
            INCOMPLETE
        );
        Ok(())
    }

    pub(super) fn replace(&self, options: &OpenOptions, next: Option<&Self>) -> Result<()> {
        purge::update_sealing(
            &options.data_dir.join("memory"),
            &options.project_scope,
            Some(self),
            next,
        )
    }

    pub(super) async fn roll_back(&self, options: &OpenOptions) -> Result<()> {
        let active = project_directory(&options.data_dir, &options.project_scope)?;
        let paths = Paths::new(&active, self.operation)?;
        self.ensure(options, SealStatus::OriginalRetained)?;
        let displaced = physical(&active)?.is_none();
        let path = if displaced { &paths.prior } else { &active };
        let (original_id, stage_id) = self.current_ids(&active)?;
        let mut original = lease(options, path, original_id).await?;
        if displaced {
            self.ensure(options, SealStatus::OriginalRetained)?;
            original.move_to(&active)?;
        }
        if physical(&paths.stage)?.is_some() {
            let stage = lease(options, &paths.stage, stage_id).await?;
            self.ensure(options, SealStatus::OriginalRetained)?;
            // blocking-review: Keep the live lease and startup guard until the exact unpublished stage is retired.
            stage.remove_tree()?;
        }
        self.ensure(options, SealStatus::OriginalRetained)?;
        self.replace(options, None)
    }

    pub(super) async fn finish(mut self, options: &OpenOptions, selected: &Project) -> Result<()> {
        let active = project_directory(&options.data_dir, &options.project_scope)?;
        let paths = Paths::new(&active, self.operation)?;
        let (original_id, stage_id) = self.current_ids(&active)?;
        let _published = lease(options, &active, stage_id).await?;
        self.ensure(options, SealStatus::CleanupRequired)?;
        if physical(&paths.prior)?.is_some() {
            let original = lease(options, &paths.prior, original_id).await?;
            selected.revalidate_async().await?;
            self.ensure(options, SealStatus::CleanupRequired)?;
            if !self.retiring {
                let mut next = self.clone();
                next.retiring = true;
                self.replace(options, Some(&next))?;
                self = next;
            }
            self.ensure(options, SealStatus::CleanupRequired)?;
            #[cfg(test)]
            tests::cut(options, "retiring");
            // blocking-review: Consume the proved predecessor under its native lease before clearing durable intent.
            original.remove_tree()?;
            #[cfg(test)]
            tests::cut(options, "removed");
        }
        self.ensure(options, SealStatus::CleanupRequired)?;
        self.replace(options, None)
    }
}
