//! One invocation snapshot, with the control host's non-interactive policy.
use super::*;

/// Required directories and optional explicit launch settings. Relative
/// paths follow the host process's working directory. No CLI parsing occurs.
#[must_use]
pub struct Builder {
    cli: Cli,
    reviews: ReviewAuthority,
}

impl Builder {
    /// Start in a project directory with a base directory for private Kuru data.
    pub fn new(workspace: impl Into<PathBuf>, data: impl Into<PathBuf>) -> Self {
        Self {
            cli: Cli {
                plain: false,
                profile: None,
                directory: workspace.into(),
                config: None,
                config_values: Vec::new(),
                data_dir: Some(data.into()),
                recover_memory: false,
                provider: None,
                mode: None,
                model: None,
                effort: None,
                resume: None,
                continue_session: false,
                allow_write: false,
                allow_shell: false,
                shell_profile: None,
                no_dream: false,
                debug: false,
                metrics: None,
                trust_workspace_once: false,
                command: Some(Command::Control {
                    command: ControlCommand::Host {
                        review_tools: None,
                        review_instructions: false,
                    },
                }),
            },
            reviews: ReviewAuthority::default(),
        }
    }

    /// Pin a local user for this launch. `"default"` retains the original
    /// data directory. Otherwise a named user gets a separate subdirectory.
    /// Without a pin, preparation follows the terminal's remembered choice.
    /// The ordinary CLI name rules are checked by [`Self::prepare`].
    pub fn profile(mut self, name: impl Into<String>) -> Self {
        self.cli.profile = Some(name.into());
        self
    }

    /// Select a configuration file as host authority. Never take this path
    /// from an untrusted project. Automatic repository layers remain separate.
    pub fn config(mut self, path: impl Into<PathBuf>) -> Self {
        self.cli.config = Some(path.into());
        self
    }

    /// Reopen a session belonging to this exact checkout.
    pub fn resume(mut self, id: impl Into<String>) -> Self {
        self.cli.resume = Some(id.into());
        self
    }

    /// Receive tool offers for a human to answer once. By default prompts
    /// are refused. This does not enable workspace or instruction approvals.
    pub fn review_tools(mut self) -> Self {
        self.reviews.tools = ToolReview::Once;
        self
    }

    /// Receive separate requests to trust nested project instructions and
    /// selected project skill content. The full encoded offer must fit 64 KiB.
    /// This never enables tool or persistent workspace approvals.
    pub fn review_instructions(mut self) -> Self {
        self.reviews.instructions = true;
        self
    }

    /// Capture authority without opening configured memory or a provider.
    pub async fn prepare(self) -> Result<Prepared> {
        let Self { mut cli, reviews } = self;
        let (cli, root, exclusion, user) = tokio::task::spawn_blocking(move || {
            let profiles::Paths { cwd, data, user } = profiles::Paths::resolve(&cli)?;
            cli.profile = user.launch_override(&cli).map(str::to_owned);
            let root = Directory::open(&cwd, Privacy::Inherited, NameRetention::Movable)?;
            let exclusion = profiles::exclusion(&data)?;
            Ok::<_, anyhow::Error>((cli, Arc::new(root), Arc::new(exclusion), user))
        })
        .await??;
        let sources = session::Sources::new(user);
        let snapshot = sources.capture(&cli, &root, &exclusion).await?;
        let claims = snapshot.manifest().filtered(&relevant_claims(&cli));
        let review = (!claims.claims().is_empty()).then(|| manifest_text(&root, &claims, None));
        Ok(Prepared {
            cli,
            reviews,
            root,
            exclusion,
            snapshot,
            review,
        })
    }
}

/// A retained workspace and its immutable launch snapshot. Drop to decline.
#[must_use]
pub struct Prepared {
    cli: Cli,
    reviews: ReviewAuthority,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    snapshot: ConfigSnapshot,
    review: Option<String>,
}

impl Prepared {
    /// Safe description of the applicable automatic authority, if present.
    /// Existing persistent approvals are checked again when opening.
    pub fn review(&self) -> Option<&str> {
        self.review.as_deref()
    }

    /// Start with a one-invocation approval. Call only after a person has
    /// agreed to the complete review above. No approval is written.
    pub async fn approve_once(mut self) -> Result<Session> {
        self.cli.trust_workspace_once = true;
        self.open().await
    }

    /// Start without automatically approving anything. A changed or
    /// unapproved manifest fails before any configured authority is used.
    pub async fn open(self) -> Result<Session> {
        // Check the full startup and rollback future's Send bound here.
        // A host spawning an SDK session need not raise its recursion limit
        // to prove traits through every nested driver and storage future.
        let launch: futures::future::BoxFuture<'static, _> = Box::pin(self.open_inner());
        launch.await
    }

    async fn open_inner(self) -> Result<Session> {
        let Self {
            cli,
            reviews,
            root,
            exclusion,
            snapshot,
            ..
        } = self;
        let data = exclusion.path().to_owned();
        preflight_workspace(&cli, &root, &data, &snapshot, None).await?;
        let snapshot = snapshot.for_command(relevant_claims(&cli));
        let project = Project::from_root(root).await?;
        report_project_notice(&project)?;
        let scope = project.scope();
        let mut options = MemoryOptions::new(data.clone(), scope.clone());
        options.config = snapshot.memory_config()?;
        let (directory, exists) = {
            let root = project.workspace_root();
            let data = data.clone();
            tokio::task::spawn_blocking(move || {
                root.revalidate()?;
                check_state_path(&data, &root, Some(&exclusion))?;
                let directory = Directory::ensure_private(&data)?;
                exclusion.verify_directory(&directory)?;
                Directory::ensure_private(&data.join("locks"))?;
                Ok::<_, anyhow::Error>((Arc::new(directory), MemoryStore::exists(&data, &scope)?))
            })
            .await??
        };
        let legacy = !exists && legacy_present(&data).await?;
        let cold = !exists && !legacy;
        if cold {
            // Validate the complete configuration before creating a store.
            ensure!(cli.resume.is_none(), "no session in this project");
            snapshot.finalize(&ProjectPreferences::default())?;
        }
        let lease = project_lease(&data, &project, !legacy).await?;
        project.revalidate_async().await?;
        let prompt = if exists {
            MemoryPrompt::Existing
        } else {
            MemoryPrompt::New
        };
        let memory = open_memory(options, project.workspace(), false, prompt, &mut None).await?;
        let setup = async {
            let lease = if legacy {
                drop(lease);
                project_lease(&data, &project, true).await?
            } else {
                lease
            };
            let preferences = Harness::load_preferences(&memory, project.workspace()).await?;
            let config = snapshot.finalize(&preferences)?;
            report_unavailable_agents(&config);
            let resume = cli.resume.as_deref();
            if let Some(id) = resume {
                ensure!(
                    session::Destination::lookup(&memory, &project, id)
                        .await?
                        .is_none(),
                    "resume from the session's own checkout"
                );
            } else {
                config.mode_profile(config.mode)?;
            }
            let workspace = session::Workspace {
                project,
                snapshot,
                config,
                preferences,
                memory: memory.clone(),
                images: Default::default(),
            };
            let ready =
                Box::pin(workspace.start(&cli, &directory, None, resume, None, cold)).await?;
            Ok::<_, anyhow::Error>((ready, lease))
        }
        .await;
        match setup {
            Ok((ready, lease)) => start(ready, lease, directory, reviews).await,
            Err(error) => finish(Err(error), memory.close().await, "SDK launch"),
        }
    }
}
