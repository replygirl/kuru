//! Stopped-store sealing. The managed facade owns maintenance admission.
//! Startup and lifecycle locks also exclude ordinary local opens and pins.
use super::*;
use crate::{
    backup::{BackupCancellation, ImageRuntime},
    project::Project,
    sealing::{DirectoryKey, RecoveryPresentation},
};

mod control;
pub(super) use control::Intent;
use control::{Paths, lease, physical};

#[cfg(test)]
mod tests;

pub(super) const INCOMPLETE: &str = "project sealing is incomplete. Preserve the memory directories and retry `kuru memory seal --yes`";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SealStatus {
    Absent,
    Plain,
    OriginalRetained,
    CleanupRequired,
    Sealed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SealOutcome {
    Converted,
    AlreadySealed,
    CleanupCompleted,
}

pub(crate) fn status(data: &Path, scope: &str) -> Result<SealStatus> {
    let active = project_directory(data, scope)?;
    if let Some(intent) = purge::open_control(data, scope)? {
        return intent.inspect(data, scope);
    }
    if physical(&active)?.is_none() {
        return Ok(SealStatus::Absent);
    }
    checked_activation(&active, scope)?;
    Ok(if crate::server::protection(&active, scope)?.1.is_some() {
        SealStatus::Sealed
    } else {
        SealStatus::Plain
    })
}

fn timeout(options: &OpenOptions) -> Duration {
    Duration::from_secs(options.config.startup_timeout_secs)
}

/// Under the ordinary startup lock, before any missing-store decision.
/// Never continue construction or remove a published predecessor on open.
pub(super) async fn recover_before_open(options: &OpenOptions, intent: Intent) -> Result<()> {
    if intent.inspect(&options.data_dir, &options.project_scope)? == SealStatus::OriginalRetained {
        ensure!(!options.read_only && !options.preserve_schema, INCOMPLETE);
        intent.roll_back(options).await?;
    }
    Ok(())
}

pub(crate) async fn run(
    options: OpenOptions,
    selected: Project,
    present: Option<RecoveryPresentation>,
) -> Result<SealOutcome> {
    ensure!(
        !options.read_only
            && !options.serving
            && !options.preserve_schema
            && options.expected_instance.is_none()
            && options.legacy_source_scope.is_none()
            && selected.scope() == options.project_scope,
        "sealing requires an existing writable project"
    );
    let data = &options.data_dir;
    let scope = &options.project_scope;
    let active = project_directory(data, scope)?;
    let memory = active.parent().context("missing memory parent")?;
    selected.revalidate_async().await?;
    let path = memory.to_owned();
    let (parent, locks) = tokio::task::spawn_blocking(move || -> Result<_> {
        let parent = files::open_directory(&path, Privacy::OwnerOnly, NameRetention::Pinned)
            .context("no accessible project memory to seal")?;
        private_dir(&path.join("locks"))?;
        let locks = files::open_directory(
            &path.join("locks"),
            Privacy::OwnerOnly,
            NameRetention::Pinned,
        )?;
        Ok((parent, locks))
    })
    .await??;
    let name = files::name(&active)?;
    // blocking-review: Bind the exact startup lock to its pinned directory before waiting.
    let guard = acquire_lock(locks.lock_file(name)?, timeout(&options)).await?;
    locks.verify(name, &guard)?;
    let _publication = crate::joint::Gate::open(&options).await?;
    selected.revalidate_async().await?;
    let mut pending = purge::open_control(data, scope)?;
    if let Some(intent) = &pending
        && intent.inspect(data, scope)? == SealStatus::OriginalRetained
    {
        intent.roll_back(&options).await?;
        pending = None;
    }
    let source = active.clone();
    let owner = scope.clone();
    let (original, ready, instance, seal) = tokio::task::spawn_blocking(move || -> Result<_> {
        ensure!(physical(&source)?.is_some(), "no existing project to seal");
        let parent = source.parent().context("missing memory parent")?;
        let original = purge::sole_active(parent, &owner)?;
        let ready = checked_activation(&source, &owner)?;
        let (instance, seal) = crate::server::protection(&source, &owner)?;
        Ok((original, ready, instance, seal))
    })
    .await??;
    if let Some(marker) = seal {
        let job = Job::new(&options, &selected).await?;
        let _guard = job.verify(&active, &instance, marker, None, guard).await?;
        if let Some(intent) = pending {
            intent.finish(&options, &selected).await?;
            return Ok(SealOutcome::CleanupCompleted);
        }
        return Ok(SealOutcome::AlreadySealed);
    }
    ensure!(pending.is_none(), INCOMPLETE);
    let key = options.sealing.enroll(data, present).await?;
    let job = Job::new(&options, &selected).await?;
    let operation = Uuid::new_v4();
    let paths = Paths::new(&active, operation)?;
    let original_lease = lease(&options, &active, original).await?;
    selected.revalidate_async().await?;
    locks.verify(name, &guard)?;
    ensure!(physical(&paths.prior)?.is_none(), INCOMPLETE);
    // blocking-review: Create the empty private stage under the pinned parent and immediately record its physical identity.
    let stage = parent.create_private_directory(files::name(&paths.stage)?)?;
    let intent = Intent {
        operation,
        original,
        stage: stage.identity().to_bytes(),
        instance,
        protected: None,
        retiring: false,
    };
    purge::update_sealing(memory, scope, None, Some(&intent))?;
    drop((original_lease, stage));
    job.convert(paths, intent, ready, key, guard)
        .await
        .context(INCOMPLETE)
}

struct Job<'a> {
    options: &'a OpenOptions,
    selected: &'a Project,
    runtime: ImageRuntime,
}

impl<'a> Job<'a> {
    async fn new(options: &'a OpenOptions, selected: &'a Project) -> Result<Self> {
        let runtime = crate::backup::image_runtime(options).await?;
        Ok(Self {
            options,
            selected,
            runtime,
        })
    }

    fn server(&self, path: &Path, scope: &str, existing: Option<&str>) -> ServerOptions {
        ServerOptions {
            expected_instance: existing.map(str::to_owned),
            binary: self.runtime.binary.clone(),
            directory: path.to_owned(),
            project_scope: scope.to_owned(),
            supervisor: self.runtime.supervisor.clone(),
            timeout: timeout(self.options),
            read_only: existing.is_some(),
            retained: None,
            lifecycle_root: self.runtime.lifecycle_root.clone(),
            ticks: None,
        }
    }

    // Each reopen resolves the actual credential and reads the checked map,
    // usage branch, refs and project schema independently of the builder.
    async fn verify(
        &self,
        path: &Path,
        instance: &str,
        protected: [u8; 32],
        expected: Option<&[crate::backup::BackupRef]>,
        guard: File,
    ) -> Result<File> {
        let scope = &self.options.project_scope;
        let check = || -> Result<()> {
            checked_activation(path, scope)?;
            let (owner, marker) = crate::server::protection(path, scope)?;
            ensure!(owner == instance && marker == Some(protected), INCOMPLETE);
            Ok(())
        };
        check()?;
        let server = Server::open_authorized(
            self.server(path, scope, Some(instance)),
            Some(guard),
            &self.options.sealing,
        )
        .await?;
        let inspected = crate::pool::within(QUERY_TIMEOUT, async {
            ensure!(server.sealed() && server.instance() == instance, INCOMPLETE);
            let inspection =
                backup_validation::inspect(&server, &BackupCancellation::default()).await?;
            check_project_version(inspection.schema_version)?;
            if let Some(expected) = expected {
                ensure!(
                    inspection
                        .refs
                        .iter()
                        .filter(|r| r.name != crate::sealing::history::BRANCH)
                        .eq(expected.iter()),
                    "the protected branch inventory changed before publication"
                );
            }
            if inspection
                .refs
                .iter()
                .any(|r| r.name == usage_ledger::BRANCH)
            {
                let ledger = server.pool(usage_ledger::BRANCH).await?;
                usage_ledger::validate_restored_content(&ledger).await?;
            }
            anyhow::Ok(())
        })
        .await;
        let guard = server.close_installed_guard().await?;
        inspected??;
        check()?;
        Ok(guard)
    }

    async fn convert(
        &self,
        paths: Paths,
        intent: Intent,
        ready: Activation,
        key: DirectoryKey,
        guard: File,
    ) -> Result<SealOutcome> {
        let scope = &self.options.project_scope;
        intent.ensure(self.options, SealStatus::OriginalRetained)?;
        let source = Server::open_authorized(
            self.server(&paths.active, scope, Some(&intent.instance)),
            Some(guard),
            &Default::default(),
        )
        .await?;
        let built = self.rebuild(&source, &paths, ready, key, &intent).await;
        let guard = source.close_installed_guard().await?;
        let (marker, expected) = built?;
        let guard = self
            .verify(
                &paths.stage,
                &intent.instance,
                marker,
                Some(&expected),
                guard,
            )
            .await?;
        let mut verified = intent.clone();
        verified.protected = Some(marker);
        intent.replace(self.options, Some(&verified))?;
        self.publish(&paths, &verified).await?;
        let _guard = self
            .verify(
                &paths.active,
                &verified.instance,
                marker,
                Some(&expected),
                guard,
            )
            .await?;
        verified.finish(self.options, self.selected).await?;
        Ok(SealOutcome::Converted)
    }

    async fn rebuild(
        &self,
        source: &Server,
        paths: &Paths,
        mut ready: Activation,
        key: DirectoryKey,
        intent: &Intent,
    ) -> Result<([u8; 32], Vec<crate::backup::BackupRef>)> {
        let scope = &self.options.project_scope;
        let sql_scope = source.sql_origin().1;
        ensure!(
            !source.sealed()
                && source.instance() == intent.instance
                && physical(&paths.stage)? == Some(intent.stage),
            INCOMPLETE
        );
        crate::server::seed_sealed_identity(&paths.stage, sql_scope, &key)?;
        let target = Server::open_authorized(
            self.server(&paths.stage, sql_scope, None),
            None,
            &self.options.sealing,
        )
        .await?;
        let built = crate::pool::within(QUERY_TIMEOUT, replay::build(source, &target, scope)).await;
        #[cfg(test)]
        if matches!(&built, Ok(Ok(_))) {
            tests::cut(self.options, "building");
        }
        target.close().await?;
        let (history, refs) = built??;
        let _stage = lease(self.options, &paths.stage, intent.stage).await?;
        let (instance, owner) = target.sql_origin();
        crate::server::finish_protected_identity(&paths.stage, owner, instance, &key, history)?;
        if let Some(receipt) = &mut ready.restore {
            receipt.sql_origin_instance = instance.to_owned();
            ensure!(receipt.sql_origin_scope == owner, INCOMPLETE);
        }
        write_json(&paths.stage.join("ready.json"), &ready)?;
        checked_activation(&paths.stage, scope)?;
        let marker = crate::server::protection(&paths.stage, scope)?
            .1
            .context(INCOMPLETE)?;
        Ok((marker, refs))
    }

    async fn publish(&self, paths: &Paths, intent: &Intent) -> Result<()> {
        let mut original = lease(self.options, &paths.active, intent.original).await?;
        let mut stage = lease(self.options, &paths.stage, intent.stage).await?;
        self.selected.revalidate_async().await?;
        intent.ensure(self.options, SealStatus::OriginalRetained)?;
        ensure!(physical(&paths.stage)? == Some(intent.stage), INCOMPLETE);
        intent.verify_stage(&paths.stage, &self.options.project_scope)?;
        #[cfg(test)]
        tests::cut(self.options, "verified");
        original.move_to(&paths.prior)?;
        #[cfg(test)]
        tests::cut(self.options, "displaced");
        self.selected.revalidate_async().await?;
        intent.ensure(self.options, SealStatus::OriginalRetained)?;
        intent.verify_stage(&paths.stage, &self.options.project_scope)?;
        stage.move_to(&paths.active)?;
        #[cfg(test)]
        tests::cut(self.options, "published");
        intent.ensure(self.options, SealStatus::CleanupRequired)
    }
}
