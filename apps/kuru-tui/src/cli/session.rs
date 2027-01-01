//! A session owns its execution workspace. Only explicit invocation choices
//! and the checked project service can cross a worktree boundary.

use super::*;
use crate::headless::{RunInput, RunSignal};
use crate::{authentication::session::Terminal, memory_notice::MemoryNotice};
use kuru_memory::SessionCatalogRecord;

/// Inspection works against the checked existing store, including an older
/// worktree's separate store. No driver or provider is opened for it.
pub(super) async fn inspect(
    command: &SessionCommand,
    memory: &MemoryStore,
    scope: &str,
    cwd: &Path,
) -> Result<()> {
    use crate::memory_export::{OutputTarget, StagedExport};
    match command {
        SessionCommand::Export {
            session,
            format,
            output,
        } => crate::session_export::export(memory, session, *format, output.as_deref(), cwd).await,
        SessionCommand::Workers { session } => {
            let mut page = memory
                .workers(memory.history_scope(scope)?, session)?
                .page()
                .await?;
            loop {
                let batch = page.clone();
                tokio::task::spawn_blocking(move || -> Result<()> {
                    let mut out = io::stdout().lock();
                    for info in batch.rows() {
                        serde_json::to_writer(&mut out, info)?;
                        writeln!(out)?;
                    }
                    Ok(())
                })
                .await??;
                if !page.advance().await? {
                    return Ok(());
                }
            }
        }
        SessionCommand::WorkerExport {
            session,
            worker,
            output,
        } => {
            let transcript = memory
                .workers(memory.history_scope(scope)?, session)?
                .read(worker)
                .await
                .map_err(|_| {
                    anyhow::anyhow!("could not read that worker in the selected session")
                })?;
            let (output, cwd) = (output.clone(), cwd.to_owned());
            tokio::task::spawn_blocking(move || {
                let target = OutputTarget::open(&output, &cwd)?;
                let mut staged = StagedExport::new(target.directory())?;
                serde_json::to_writer_pretty(staged.file_mut()?, &transcript)?;
                staged.complete()?;
                staged.publish(target)
            })
            .await?
        }
        _ => bail!("a writable session command cannot run during inspection"),
    }
}

#[derive(Clone)]
pub(super) struct Sources {
    user: profiles::User,
    user_prompts: Option<kuru_core::UserPrompts>,
    managed: Option<PathBuf>,
}

impl Sources {
    pub(super) fn new(user: profiles::User) -> Self {
        Self {
            user_prompts: user.directory.as_deref().map(kuru_core::UserPrompts::new),
            user,
            managed: std::env::var_os("KURU_MANAGED_CONFIG").map(PathBuf::from),
        }
    }

    /// A login job may not inherit the terminal's environment. Never drop
    /// an explicit managed policy or substitute another user's settings.
    pub(super) fn scheduled(
        &self,
        profile: &str,
        config: Option<PathBuf>,
        managed: Option<PathBuf>,
    ) -> Result<Self> {
        ensure!(
            profile == self.user.name && config == self.user.directory,
            "check-in profile or personal settings directory changed"
        );
        let mut sources = self.clone();
        if let Some(required) = managed {
            ensure!(
                sources
                    .managed
                    .as_ref()
                    .is_none_or(|current| *current == required),
                "check-in managed settings directory changed"
            );
            sources.managed = Some(required);
        }
        Ok(sources)
    }

    pub(super) async fn personal_keys(
        &self,
        root: &Arc<Directory>,
        exclusion: &Arc<DirectoryExclusion>,
    ) -> Result<crate::ui::Keys> {
        let directory = self.user.directory.clone();
        let root = root.clone();
        let exclusion = exclusion.clone();
        tokio::task::spawn_blocking(move || crate::ui::Keys::load(directory, &root, exclusion))
            .await?
    }

    pub(super) async fn read(
        &self,
        cli: &Cli,
        root: &Arc<Directory>,
        exclusion: &Arc<DirectoryExclusion>,
    ) -> Result<ConfigSnapshot> {
        let local = discovered_local(root, exclusion).await?;
        let sources = self.clone();
        let config = cli.config.clone();
        let overrides = invocation_overrides(cli);
        let root = root.clone();
        let exclusion = exclusion.clone();
        tokio::task::spawn_blocking(move || -> Result<_> {
            let settings = sources.user.configuration(config.as_deref())?;
            let snapshot = ConfigSnapshot::parse_for_launch(
                settings.as_deref(),
                sources.user_prompts.as_ref(),
                root.path(),
                local
                    .as_ref()
                    .map(|(path, content)| (path.as_path(), content.as_str())),
                config.as_deref(),
                sources.managed.as_deref(),
                &crate::commands::built_in_names(),
                overrides,
                exclusion,
            )?;
            root.revalidate()
                .context("workspace changed while configuration was being reviewed")?;
            Ok(snapshot)
        })
        .await?
    }

    pub(super) async fn capture(
        &self,
        cli: &Cli,
        root: &Arc<Directory>,
        exclusion: &Arc<DirectoryExclusion>,
    ) -> Result<ConfigSnapshot> {
        Self::activate(cli, self.read(cli, root, exclusion).await?)
    }

    pub(super) fn activate(cli: &Cli, snapshot: ConfigSnapshot) -> Result<ConfigSnapshot> {
        // The receiver captures a project for each delivery. Its own output
        // stays limited to connection state.
        if !matches!(
            cli.command,
            Some(Command::Gateway {
                command: GatewayCommand::Run { .. }
            })
        ) {
            for notice in snapshot.instruction_notices() {
                eprintln!("{notice}");
            }
            for notice in snapshot.prompt_catalog().notices() {
                eprintln!("{notice}");
            }
        }
        if matches!(cli.command, Some(Command::Config { .. })) {
            Ok(snapshot)
        } else {
            snapshot.bind_workspace_targets()
        }
    }
}

/// The project is resolved from its own Git metadata. A catalog path only
/// supplies constraints for that lookup and never a trusted execution path.
#[derive(Debug)]
pub(crate) struct Destination {
    project: Project,
    selected: SessionCatalogRecord,
}

impl Destination {
    pub(crate) async fn lookup(
        memory: &MemoryStore,
        current: &Project,
        session: &str,
    ) -> Result<Option<Box<Self>>> {
        let selected = Harness::resumable_catalog(memory, current.workspace(), session).await?;
        if memory.session_in_workspace(current, &selected)? {
            return Ok(None);
        }
        Self::resolve(memory, current, selected).await.map(Some)
    }

    pub(crate) async fn resolve(
        memory: &MemoryStore,
        current: &Project,
        selected: SessionCatalogRecord,
    ) -> Result<Box<Self>> {
        let memory = memory.clone();
        let current = current.clone();
        tokio::task::spawn_blocking(move || {
            let project = memory.session_workspace(&current, &selected)
                .context("This session's checkout is unavailable. Export the session or fork it into this directory.")?;
            Ok(Box::new(Self { project, selected }))
        }).await?
    }
}

pub(crate) struct Launcher {
    pub(super) metrics: kuru_runtime::OperationMetrics,
    pub(super) cli: Cli,
    pub(super) sources: Sources,
    pub(super) data: Arc<Directory>,
    pub(super) exclusion: Arc<DirectoryExclusion>,
}

pub(super) struct Workspace {
    pub project: Project,
    pub snapshot: ConfigSnapshot,
    pub config: Config,
    pub preferences: ProjectPreferences,
    pub memory: MemoryStore,
    pub images: kuru_connectors::images::Attachments,
}

pub(crate) struct Ready {
    pub(super) memory: MemoryStore,
    pub(super) login_provider: Arc<dyn Provider>,
    pub(super) root: Arc<Directory>,
    pub(super) harness: Harness,
    pub(super) controls: Option<Controls>,
    pub(super) host: Option<crate::control::Local>,
    pub(super) input: RunInput,
}

pub(crate) struct Controls {
    pub local: Option<crate::control::Local>,
    pub models: Vec<ModelInfo>,
    pub registry: commands::Registry,
    pub projection: Option<(kuru_core::ConfigDisplayProjection, ChoicePins)>,
    pub accounts: Option<Terminal>,
    pub notice: Option<MemoryNotice>,
    pub separate: Option<MemoryNotice>,
    pub directory: Option<String>,
}

pub(super) fn session_tools(
    root: &Arc<Directory>,
    data: &Directory,
    config: &Config,
    snapshot: &ConfigSnapshot,
    trust_once: bool,
    guest: bool,
) -> Result<ToolHost> {
    let exclusion = snapshot
        .directory_exclusion()
        .context("missing workspace exclusion")?;
    let gate = Arc::new(crate::instruction_gate::NestedInstructionGate::new(
        root.clone(),
        data.path().to_owned(),
        snapshot.clone(),
        trust_once,
    ));
    let has_skills = snapshot.prompt_catalog().skills().next().is_some();
    Ok(scoped_permission_host(
        exclusion.clone(),
        root.clone(),
        config,
        snapshot,
        true,
        guest,
    )?
    .with_instruction_gate(gate.clone())
    .with_skill_gate(gate, has_skills))
}

impl Ready {
    /// The previous session could not finish a prepared exchange.
    pub(super) async fn cancel<T>(mut self, error: anyhow::Error) -> Result<T> {
        let result = finish(
            Err(error),
            self.harness.shutdown(false).await,
            "new session",
        );
        finish(result, self.memory.close().await, "new workspace")
    }
}

pub(crate) type ChoicePins = std::collections::BTreeMap<&'static str, String>;

impl Launcher {
    pub(crate) fn permission_preferences(
        &self,
        root: Arc<Directory>,
    ) -> Result<crate::permission_store::review::Preferences> {
        crate::permission_store::review::Preferences::open(&self.data, root, &self.exclusion)
    }

    pub(crate) fn local_user(&self) -> &str {
        self.cli.local_user()
    }

    pub(crate) fn plain(&self) -> bool {
        self.cli.plain
    }

    pub(crate) async fn save_choice(
        &self,
        harness: &Harness,
        request: &SetChoice,
    ) -> Result<(String, ChoicePins)> {
        let root = harness.workspace_project().workspace_root();
        // A save reviews fresh input for this edit alone. It never installs
        // newly discovered commands, tools or providers into the session.
        let snapshot = self.sources.read(&self.cli, &root, &self.exclusion).await?;
        let mut pins = snapshot.choice_pins()?;
        if request.is_local() {
            pins.entry(request.choice()?.key())
                .or_insert_with(|| ".kuru/config.local.toml".into());
        }
        let saved = Harness::load_preferences(harness.memory(), root.path()).await?;
        let report = request
            .save(&root, &self.exclusion, &snapshot, Some(&saved))
            .await?;
        Ok((report, pins))
    }

    async fn check_destination(&self, project: &Project) -> Result<()> {
        let data = self.data.clone();
        let exclusion = self.exclusion.clone();
        let project = project.clone();
        tokio::task::spawn_blocking(move || {
            project.revalidate()?;
            exclusion.verify_directory(&data)?;
            check_state_path(data.path(), &project.workspace_root(), Some(&exclusion))
        })
        .await?
    }

    /// Stage another, independent driver on the same live memory service.
    /// No work on the old driver is cancelled or released during this step.
    pub(crate) async fn transfer(
        &self,
        current: &MemoryStore,
        destination: Destination,
        signal: Option<&mut RunSignal>,
    ) -> Result<Box<Ready>> {
        let Destination { project, selected } = destination;
        self.check_destination(&project).await?;
        let scope = project.scope();
        let instance = current.store_instance(&scope)?;
        let generation = current.handoff_generation()?;
        let root = project.workspace_root();
        let data = self.data.path();
        writeln!(
            io::stderr().lock(),
            "Resuming in {:?}. Tools use this directory.",
            root.path()
        )?;
        let snapshot = self
            .sources
            .capture(&self.cli, &root, &self.exclusion)
            .await?;
        project.revalidate_async().await?;
        preflight_workspace(&self.cli, &root, data, &snapshot, Some(&project)).await?;
        self.check_destination(&project).await?;
        let mut options = MemoryOptions::new(data.to_owned(), scope.clone());
        let snapshot = snapshot.for_command(relevant_claims(&self.cli));
        options.config = snapshot.memory_config()?;
        let memory = MemoryStore::attach_for_handoff(
            options,
            project.workspace().to_owned(),
            kuru_platform::running_executable()?,
            generation,
        )
        .await?;
        let outcome = async {
            ensure!(
                memory.store_instance(&scope)? == instance,
                "the selected project store changed during resume"
            );
            let preferences = Harness::load_preferences(&memory, project.workspace()).await?;
            let config = snapshot.finalize(&preferences)?;
            report_unavailable_agents(&config);
            let target = Workspace {
                project,
                snapshot,
                config,
                preferences,
                memory: memory.clone(),
                images: Default::default(),
            };
            self.start(
                target,
                Some(&selected.session_id),
                Some(&selected),
                false,
                signal,
            )
            .await
        }
        .await;
        match outcome {
            Ok(ready) => Ok(ready),
            Err(error) => finish(Err(error), memory.close().await, "new workspace"),
        }
    }

    pub(super) async fn start(
        &self,
        mut workspace: Workspace,
        resume: Option<&str>,
        expected: Option<&SessionCatalogRecord>,
        cold: bool,
        signal: Option<&mut RunSignal>,
    ) -> Result<Box<Ready>> {
        // Only the chosen, trusted workspace may interpret an attachment
        // path. On resume this can be a different physical checkout.
        if let Some(Command::Run { images, .. }) = &self.cli.command
            && !images.is_empty()
        {
            workspace.project.revalidate_async().await?;
            let tools = permission_host(
                workspace
                    .snapshot
                    .directory_exclusion()
                    .context("image input needs a checked state directory")?
                    .clone(),
                workspace.project.workspace_root(),
                &workspace.config,
                &workspace.snapshot,
                false,
            )?;
            workspace.images = Box::pin(crate::headless::capture_images(
                &tools,
                images,
                signal.context("image input needs a cancellation signal")?,
            ))
            .await?;
        }
        workspace
            .start(
                &self.cli,
                &self.data,
                Some(&self.metrics),
                resume,
                expected,
                cold,
            )
            .await
    }
}

pub(super) struct DeliveryInput<'a> {
    pub delivery: &'a kuru_runtime::control::channel::Delivery<'a>,
    pub prompt: &'a str,
    pub target: &'a kuru_gateway::Target,
    pub fresh: bool,
}

#[derive(Default)]
pub(super) struct Start<'a> {
    pub metrics: Option<&'a kuru_runtime::OperationMetrics>,
    pub resume: Option<&'a str>,
    pub expected: Option<&'a SessionCatalogRecord>,
    pub cold: bool,
    pub delivery: Option<DeliveryInput<'a>>,
}

impl Workspace {
    pub(super) async fn start(
        self,
        cli: &Cli,
        data: &Arc<Directory>,
        metrics: Option<&kuru_runtime::OperationMetrics>,
        resume: Option<&str>,
        expected: Option<&SessionCatalogRecord>,
        cold: bool,
    ) -> Result<Box<Ready>> {
        self.start_checked(
            cli,
            data,
            Start {
                metrics,
                resume,
                expected,
                cold,
                delivery: None,
            },
        )
        .await
    }

    pub(super) async fn start_checked(
        self,
        cli: &Cli,
        data: &Arc<Directory>,
        start: Start<'_>,
    ) -> Result<Box<Ready>> {
        let Start {
            metrics,
            resume,
            expected,
            cold,
            delivery,
        } = start;
        let Workspace {
            project,
            snapshot,
            mut config,
            preferences,
            memory,
            images,
        } = self;
        project.revalidate_async().await?;
        let root = project.workspace_root();
        let scope = project.scope();
        let exclusion = snapshot
            .directory_exclusion()
            .context("session needs a checked state directory")?;
        let interactive = cli.command.is_none();
        let served = matches!(
            cli.command,
            Some(Command::Mcp {
                command: McpCommand::Serve
            })
        );
        let admission = if served {
            Harness::admit_mcp_session(memory.clone(), project.clone(), resume).await?
        } else if resume.is_none() && matches!(cli.command, Some(Command::Serve { .. })) {
            Harness::admit_agent_listener(memory.clone(), project.clone()).await?
        } else {
            Harness::admit_session(memory.clone(), root.path(), resume).await?
        };
        let setup = async {
            ensure!(
                expected.is_none_or(|selected| admission.matches_session(selected)),
                "the selected session changed during workspace review. Open the session list again."
            );
            project.revalidate_async().await?;
            // Only explicit IDs in the selected session can have a prior
            // outcome. A refusal is just as final as a completed result.
            let schema = match &cli.command {
                Some(Command::Run { schema, .. }) => schema.clone(),
                _ => None,
            };
            let stored = match &cli.command {
                Some(Command::Run {
                    prompt: Some(prompt),
                    turn_id: Some(id),
                    ..
                }) if resume.is_some() => admission
                    .stored_headless_turn(prompt, id, &images, schema.as_deref())
                    .await
                    .transpose(),
                _ => None,
            };
            let retry = if let Some(input) = &delivery {
                let completed = input
                    .delivery
                    .completed(&admission, input.prompt, &images)
                    .await?;
                ensure!(
                    input.fresh || completed,
                    "previous delivery has no proven completion"
                );
                completed
            } else {
                stored.is_some()
            };
            if !retry {
                admission.check_model_choices(&config).await?;
            }
            let launch = crate::authentication::session::Launch {
                profile: cli.profile.as_deref(),
                explicit_data: cli.data_dir.is_some(),
                data: data.clone(),
                exclusion: exclusion.clone(),
                memory: &memory,
                scope: &scope,
                cold: cold && resume.is_none() && delivery.is_none(),
                terminal: interactive.then_some(crate::authentication::session::Review {
                    workspace: root.path(),
                    plain: cli.plain,
                }),
                retry,
            };
            let (provider, models, accounts) = launch.prepare(&mut config).await?;
            project.revalidate_async().await?;
            let notice = MemoryNotice::pending(memory.clone()).await?;
            let separate = MemoryNotice::separate(&memory, &project, data.path()).await?;
            if served
                || matches!(
                    cli.command,
                    Some(
                        Command::Run { .. }
                            | Command::Dream
                            | Command::Serve { .. }
                            | Command::Control {
                                command: ControlCommand::Host { .. }
                            }
                    )
                )
            {
                for message in notice.iter().chain(&separate) {
                    message.announce().await?;
                }
            }
            let controls = if interactive {
                Some(Controls {
                    local: None,
                    models: Vec::new(),
                    accounts,
                    notice,
                    separate,
                    directory: expected.map(|_| format!("Tools use {:?}", root.path())),
                    registry: commands::Registry::from_catalog(snapshot.prompt_catalog()),
                    projection: Some((
                        snapshot.display_projection(
                            &preferences,
                            ConfigDisplayBounds {
                                max_layers: 32,
                                max_rows: 64,
                                max_value_bytes: 384,
                                max_total_bytes: 48 * 1024,
                            },
                        )?,
                        snapshot.choice_pins()?,
                    )),
                })
            } else {
                None
            };
            let tools = session_tools(
                &root,
                data,
                &config,
                &snapshot,
                expected.is_none() && cli.trust_workspace_once,
                delivery.as_ref().is_some_and(|input| !input.target.own),
            )?;
            Ok::<_, anyhow::Error>((
                provider,
                tools,
                RunInput {
                    images,
                    stored,
                    schema,
                },
                controls,
                models,
            ))
        }
        .await;
        let (provider, tools, input, mut controls, models) = match setup {
            Ok(setup) => setup,
            Err(error) => return finish(Err(error), admission.close().await, "session admission"),
        };
        let mut harness = Harness::with_admission_and_instructions(
            config,
            root.path(),
            snapshot.instructions().to_owned(),
            admission,
            provider.clone(),
            tools,
        )
        .await?;
        if let Some(metrics) = metrics {
            harness.continue_metrics(metrics);
        }
        crate::authentication::routes::bind(&mut harness, data.clone(), exclusion.clone())?;
        crate::parents::bind(&mut harness, data.clone(), interactive)?;
        if served
            || delivery.as_ref().is_some_and(|input| {
                !input.target.own
                    || input.target.address.conversation.audience == kuru_gateway::Audience::Group
            })
        {
            harness.withhold_personal_context();
        }
        harness.use_reviewed_profiles(snapshot.prompt_catalog());
        harness.use_model_catalog(&models);
        let mut host = (interactive
            || matches!(
                cli.command,
                Some(Command::Control {
                    command: ControlCommand::Host { .. }
                })
            ))
        .then(|| crate::control::Local {
            data: data.clone(),
            root: root.clone(),
            snapshot: Arc::new(snapshot),
            config: Arc::new(harness.config.clone()),
        });
        if let Some(controls) = &mut controls {
            controls.local = host.take();
            controls.models = models;
        } else if input.stored.is_none() && delivery.is_none() {
            for notice in harness.model_notices(&models)? {
                human_stderr(&harness.config.ui, Role::Warning, &notice);
            }
        }
        Ok(Box::new(Ready {
            memory,
            root,
            login_provider: provider,
            harness,
            controls,
            host,
            input,
        }))
    }
}
