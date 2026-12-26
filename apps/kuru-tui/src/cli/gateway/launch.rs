//! Start the selected workspace with the same review and claim boundaries
//! as a local turn. No terminal, alternate checkout or implicit resume.
use super::{Service, Target, workspace};
use crate::cli::{
    Directory, Harness, MemoryOptions, MemoryStore, NameRetention, Privacy, Project, finish,
    legacy_present, preflight_workspace, project_lease, relevant_claims, sealing,
    session::{DeliveryInput, Ready, Start, Workspace},
};
use crate::trust::check_state_path;
use anyhow::{Result, ensure};
use kuru_connectors::{PermissionBinding, images::Attachments};
use std::sync::Arc;

pub(super) enum Admission {
    Driver(Box<Ready>),
    Hosted(Box<(PermissionBinding, Attachments)>),
    UnsupportedImage,
    Denied,
}

impl Service {
    async fn project(&self, target: &Target) -> Result<Project> {
        let wanted = target.workspace.clone();
        let path = wanted.root.clone();
        let state = self.exclusion.clone();
        let receiver = self.receiver.clone();
        let root = tokio::task::spawn_blocking(move || -> Result<_> {
            let root = Arc::new(Directory::open(
                &path,
                Privacy::Inherited,
                NameRetention::Movable,
            )?);
            let data = receiver.data()?;
            state.verify_directory(&data)?;
            check_state_path(data.path(), &root, Some(&state))?;
            ensure!(
                root.identity().to_bytes() == wanted.identity,
                "selected checkout changed"
            );
            Ok(root)
        })
        .await??;
        let project = Project::from_root(root).await?;
        let checked = project.clone();
        let retained = tokio::task::spawn_blocking(move || workspace(&checked)).await??;
        ensure!(retained == target.workspace, "selected project changed");
        Ok(project)
    }

    pub(super) async fn open(
        &self,
        input: DeliveryInput<'_>,
        images: Attachments,
    ) -> Result<Admission> {
        let project = self.project(input.target).await?;
        let root = project.workspace_root();
        let scheduled;
        let sources = if input.delivery.source.scheduled {
            let job = self.receiver.access(|store| store.registered()).await?;
            scheduled = self
                .sources
                .scheduled(&job.profile, job.config, job.managed)?;
            &scheduled
        } else {
            &self.sources
        };
        let snapshot = sources.capture(&self.cli, &root, &self.exclusion).await?;
        project.revalidate_async().await?;
        let state = self.receiver.clone();
        let data = tokio::task::spawn_blocking(move || state.data()).await??;
        preflight_workspace(&self.cli, &root, data.path(), &snapshot, Some(&project)).await?;
        let snapshot = snapshot.for_command(relevant_claims(&self.cli));
        let mut options = MemoryOptions::new(data.path().to_owned(), project.scope());
        options.config = snapshot.memory_config()?;
        let _lease = project_lease(data.path(), &project, true).await?;
        let scope = project.scope();
        let path = data.path().to_owned();
        let exists =
            tokio::task::spawn_blocking(move || MemoryStore::exists(&path, &scope)).await??;
        let resume = input.target.session.as_deref();
        ensure!(
            exists || (resume.is_none() && !legacy_present(data.path()).await?),
            "open the selected project locally first"
        );
        if !exists {
            snapshot.finalize(&Default::default())?;
        }
        self.check(input.target).await?;
        sealing::creation(&mut options, false).await?;
        let (_progress, opening) = MemoryStore::open_managed_observed(
            options,
            project.workspace().to_owned(),
            kuru_platform::running_executable()?,
        );
        let memory = opening.await?;
        let result = async {
            let selected = if let Some(id) = resume {
                let row = Harness::resumable_catalog(&memory, project.workspace(), id).await?;
                ensure!(
                    memory.session_in_workspace(&project, &row)?,
                    "session belongs to another checkout"
                );
                Some(row)
            } else {
                None
            };
            let preferences = Harness::load_preferences(&memory, project.workspace()).await?;
            let config = snapshot.finalize(&preferences)?;
            if input.delivery.source.scheduled && config.check_scheduled_delivery().is_err() {
                return Ok(Admission::Denied);
            }
            // Only the subscription provider accepts typed images. Leave an
            // existing delivery to the journal, even after a route change.
            if input.fresh && !images.items().is_empty() && config.provider != "codex" {
                return Ok(Admission::UnsupportedImage);
            }
            self.check(input.target).await?;
            if let Some(session) = resume
                && memory
                    .live_session_drivers()
                    .await?
                    .iter()
                    .any(|claim| claim.proof.session_id == session)
            {
                // A disappearing owner or stale endpoint never authorizes a fallback.
                let binding =
                    PermissionBinding::checked(&root, snapshot.manifest().full_digest(), &config)?;
                return Ok(Admission::Hosted(Box::new((binding, images))));
            }
            let workspace = Workspace {
                project,
                snapshot,
                config,
                preferences,
                memory: memory.clone(),
                images,
            };
            let start = Start {
                resume,
                expected: selected.as_ref(),
                cold: !exists,
                delivery: Some(input),
                metrics: None,
            };
            Box::pin(workspace.start_checked(&self.cli, &data, start))
                .await
                .map(Admission::Driver)
        }
        .await;
        match result {
            Ok(Admission::Driver(_)) => result,
            _ => finish(result, memory.close().await, "gateway project"),
        }
    }
}
