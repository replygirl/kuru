//! One reviewed root for the lifetime of the child. Project memory is opened
//! only after the inbound selector has passed the ordinary permission service.
use super::*;
use kuru_connectors::mcp_server;
use kuru_runtime::CancellationToken;
use tokio::sync::watch;

struct ServedPool<'a> {
    cli: &'a Cli,
    snapshot: &'a ConfigSnapshot,
    project: Project,
    exclusion: Arc<DirectoryExclusion>,
}

#[async_trait::async_trait]
impl mcp_server::Pool for ServedPool<'_> {
    async fn pool_state(&self, cancelled: watch::Receiver<bool>) -> Result<kuru_core::PublicPool> {
        self.project.revalidate_async().await?;
        let root = self.project.workspace_root();
        let exclusion = self.exclusion.clone();
        let scope = self.project.scope();
        let data = exclusion.path().to_owned();
        let present = tokio::task::spawn_blocking(move || -> Result<bool> {
            root.revalidate()?;
            check_state_path(&data, &root, Some(&exclusion))?;
            if !MemoryStore::exists(&data, &scope)? {
                return Ok(false);
            }
            let directory = Directory::open(&data, Privacy::OwnerOnly, NameRetention::Movable)?;
            exclusion.verify_directory(&directory)?;
            Ok(true)
        })
        .await??;
        ensure!(!*cancelled.borrow(), "cancelled");
        if !present {
            let config = self.snapshot.finalize(&ProjectPreferences::default())?;
            return kuru_runtime::public_pool(None, &self.project, &config).await;
        }
        let mut options =
            MemoryOptions::new(self.exclusion.path().to_owned(), self.project.scope());
        options.config = self.snapshot.memory_config()?;
        options.read_only = true;
        self.project.revalidate_async().await?;
        let memory = open_memory(
            options,
            self.project.workspace(),
            false,
            MemoryPrompt::Existing,
            &mut None,
        )
        .await?;
        let result = async {
            ensure!(!*cancelled.borrow(), "cancelled");
            self.project.revalidate_async().await?;
            let preferences = Harness::load_preferences(&memory, self.project.workspace()).await?;
            let config = self.snapshot.finalize(&preferences)?;
            let state = kuru_runtime::public_pool(Some(&memory), &self.project, &config).await?;
            self.project.revalidate_async().await?;
            Ok(state)
        }
        .await;
        finish(result, memory.close().await, "MCP inspection")
    }

    async fn ask_pool(
        &self,
        question: mcp_server::Question,
        cancelled: watch::Receiver<bool>,
    ) -> Result<kuru_core::PublicTurn> {
        self.with_workspace(cancelled, |workspace, data, cold, stop| async move {
            let mut ready = Box::pin(workspace.start(
                self.cli,
                &data,
                None,
                question.session.as_deref(),
                None,
                cold,
            ))
            .await?;
            let turn = uuid::Uuid::new_v4().to_string();
            let harness = &mut ready.harness;
            let answer = harness
                .run_controlled(&question.prompt, question.part.as_deref(), &turn, &stop)
                .await;
            let settled = finish(answer, harness.shutdown(false).await, "MCP turn")?;
            self.project.revalidate_async().await?;
            // Bound both the structured answer and the additional JSON-encoded
            // text content on the wire. The journal keeps the complete turn.
            let (answer, truncated) = crate::headless::public_text(&settled.text, 128 * 1024);
            Ok(kuru_core::PublicTurn {
                session: settled.session,
                turn,
                speaker: settled.speaker,
                answer,
                truncated,
                response_outcome: settled.response_outcome,
                input_tokens: settled.input_tokens,
                output_tokens: settled.output_tokens,
                limited: settled.limited,
                limit_reasons: settled.limit_reasons,
            })
        })
        .await
    }

    async fn remember(
        &self,
        mail: kuru_core::OutsideMessage,
        client: &str,
        cancelled: watch::Receiver<bool>,
    ) -> Result<String> {
        self.with_workspace(cancelled, |workspace, _, _, stop| async move {
            Harness::deliver_outside(
                workspace.memory,
                workspace.project,
                workspace.config,
                mail,
                client,
                &stop,
            )
            .await
        })
        .await
    }
}

impl ServedPool<'_> {
    async fn with_workspace<T, F>(
        &self,
        mut cancelled: watch::Receiver<bool>,
        perform: impl FnOnce(session::Workspace, Arc<Directory>, bool, CancellationToken) -> F,
    ) -> Result<T>
    where
        F: std::future::Future<Output = Result<T>>,
    {
        ensure!(!*cancelled.borrow(), "cancelled");
        let stop = CancellationToken::new();
        let work = async {
            let project = self.project.clone();
            let exclusion = self.exclusion.clone();
            let (data, exists) = tokio::task::spawn_blocking(move || -> Result<_> {
                project.revalidate()?;
                let path = exclusion.path();
                check_state_path(path, &project.workspace_root(), Some(&exclusion))?;
                let data = Arc::new(Directory::ensure_private(path)?);
                exclusion.verify_directory(&data)?;
                let exists = MemoryStore::exists(path, &project.scope())?;
                Ok((data, exists))
            })
            .await??;
            let migrate = !exists && legacy_present(data.path()).await?;
            let cold = !exists && !migrate;
            ensure!(!stop.is_cancelled(), "cancelled");
            let mut lease = Some(project_lease(data.path(), &self.project, !migrate).await?);
            let mut options = MemoryOptions::new(data.path().to_owned(), self.project.scope());
            options.config = self.snapshot.memory_config()?;
            self.project.revalidate_async().await?;
            let memory = open_memory(
                options,
                self.project.workspace(),
                false,
                MemoryPrompt::Existing,
                &mut None,
            )
            .await?;
            let result = async {
                if migrate {
                    // Only initial activation holds exclusive maintenance.
                    drop(lease.take());
                    lease = Some(project_lease(data.path(), &self.project, true).await?);
                }
                ensure!(!stop.is_cancelled(), "cancelled");
                self.project.revalidate_async().await?;
                let preferences =
                    Harness::load_preferences(&memory, self.project.workspace()).await?;
                let workspace = session::Workspace {
                    project: self.project.clone(),
                    snapshot: self.snapshot.clone(),
                    config: self.snapshot.finalize(&preferences)?,
                    preferences,
                    memory: memory.clone(),
                    images: Default::default(),
                };
                perform(workspace, data, cold, stop.clone()).await
            }
            .await;
            let settled = finish(result, memory.close().await, "MCP session");
            drop(lease);
            settled
        };
        tokio::pin!(work);
        tokio::select! {
            biased;
            _ = cancelled.changed() => {
                stop.cancel();
                work.await
            },
            result = &mut work => result,
        }
    }
}

pub(super) async fn run(
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    snapshot: &ConfigSnapshot,
    permissions: Arc<PermissionService>,
    cli: &Cli,
) -> Result<()> {
    let project = Project::from_root(root).await?;
    let pool = ServedPool {
        cli,
        snapshot,
        project,
        exclusion,
    };
    mcp_server::serve(&pool, &permissions, shutdown()).await
}

async fn shutdown() -> Result<()> {
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(windows)]
    let mut terminate = tokio::signal::windows::ctrl_break()?;
    tokio::select! {
        result=ctrl_c_cancellation()=>result,
        _=terminate.recv()=>Ok(()),
    }
}
