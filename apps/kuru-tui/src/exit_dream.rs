//! One independent exit dream. The foreground retains a live memory attachment
//! until the worker has checked the captured session and acquired its own driver.

mod control;
mod launch;

use crate::cli::{finish, project_startup_lease};
use anyhow::{Context, Result, ensure};
use kuru_connectors::{ToolHost, provider_for_private_state};
use kuru_core::{
    Config, PermissionSelector,
    authored::{Catalog, Handoff},
};
use kuru_memory::{MemoryStore, OpenOptions, SessionCatalogRecord, project::Project};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use kuru_runtime::{CancellationToken, Harness, SupersededDefinition, turn_was_cancelled};
use serde::{Deserialize, Serialize};
use std::{ffi::OsString, io::IsTerminal, path::Path, sync::Arc};
use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

pub(crate) use control::cancel;

pub(crate) type Sender = tokio::sync::oneshot::Sender<Plan>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    config: Config,
    /// The configuration never serializes its captured mode files.
    modes: Handoff,
    session: SessionCatalogRecord,
    instructions: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    plan: Plan,
    workspace: [u8; 24],
    state: [u8; 24],
    login: Option<[u8; 32]>,
    generation: String,
}

const MAX_REQUEST: usize = 16 * 1024 * 1024;

pub(crate) async fn shutdown(
    harness: &mut Harness,
    dream: bool,
    sender: Option<Sender>,
    token: &CancellationToken,
) -> Result<()> {
    let Some(sender) = sender else {
        return harness.shutdown_controlled(dream, token).await;
    };
    let target = if dream && !token.is_cancelled() {
        harness.exit_dream_target().await
    } else {
        Ok(None)
    };
    let cleanup = harness.shutdown_controlled(false, token).await;
    if let Some((session, instructions)) = finish(target, cleanup, "foreground shutdown")?
        && !token.is_cancelled()
    {
        let mut config = harness.config.clone();
        // The dream phase offers only dream_suggest. Never carry MCP
        // environment values, unrelated routes or user-turn hooks across.
        config.mcp.clear();
        config.external_agents.clear();
        config.external_agent_headers.clear();
        config
            .permissions
            .retain(|rule| matches!(rule.selector, PermissionSelector::Native { .. }));
        config.allow_shell = false;
        config.allow_write = false;
        config.hooks.pre_turn.clear();
        config.hooks.post_turn.clear();
        config.hooks.speaker_selected.clear();
        sender
            .send(Plan {
                modes: config.modes.handoff(config.mode),
                config,
                session,
                instructions,
            })
            .map_err(|_| anyhow::anyhow!("exit dream handoff is unavailable"))?;
    }
    Ok(())
}

impl Request {
    fn directories(&self, cwd: &Path, data: &Path) -> Result<(Arc<Directory>, Directory)> {
        let root = Directory::open(cwd, Privacy::Inherited, NameRetention::Movable)?;
        let state = Directory::open(data, Privacy::OwnerOnly, NameRetention::Movable)?;
        ensure!(
            root.identity().to_bytes() == self.workspace
                && state.identity().to_bytes() == self.state,
            "exit dream workspace or private state changed"
        );
        Ok((Arc::new(root), state))
    }

    async fn admit(
        self,
        memory: MemoryStore,
        scope: &str,
        root: Arc<Directory>,
        state: &Arc<Directory>,
        exclusion: Arc<DirectoryExclusion>,
    ) -> Result<Harness> {
        let mut plan = self.plan;
        plan.config.modes = Catalog::receive(plan.modes, plan.config.mode, plan.config.max_parts)?;
        let admission =
            Harness::admit_session(memory.clone(), root.path(), Some(&plan.session.session_id))
                .await?;
        let setup = async {
            ensure!(
                admission.matches_session(&plan.session),
                "exit dream session changed"
            );
            let root = root.clone();
            let protected_state = state.clone();
            let config = plan.config.clone();
            let protected = exclusion.clone();
            let tools = tokio::task::spawn_blocking(move || {
                root.revalidate()?;
                protected_state.revalidate()?;
                ToolHost::with_retained_root(root, &config)?.with_directory_exclusion(protected)
            })
            .await??;
            let provider = provider_for_private_state(&plan.config, exclusion.clone()).await?;
            ensure!(
                provider.login_binding() == self.login,
                "exit dream login changed"
            );
            let recipient = provider
                .destination()
                .context("exit dream destination unavailable")?;
            if !recipient.is_local() {
                let decisions = crate::authentication::destinations::Destinations::project(
                    state.clone(),
                    scope,
                    &memory,
                )?;
                ensure!(
                    decisions.approved(&recipient).await?,
                    "exit dream recipient unconfirmed"
                );
            }
            Ok::<_, anyhow::Error>((provider, tools))
        }
        .await;
        let (provider, tools) = match setup {
            Ok(setup) => setup,
            Err(error) => return finish(Err(error), admission.close().await, "session admission"),
        };
        let mut harness = Harness::continue_with_admission(
            plan.config,
            root.path(),
            plan.instructions,
            admission,
            provider,
            tools,
        )
        .await?;
        crate::authentication::routes::bind(&mut harness, state.clone(), exclusion)?;
        crate::parents::bind(&mut harness, state.clone(), false)?;
        Ok(harness)
    }
}

/// Another launch can adopt an edited mode file after the handoff was prepared.
/// Tell the foreground that no dream is owed, which is not a failed exit.
async fn still_owed(
    admitted: Result<Harness>,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<Option<Harness>> {
    match admitted {
        Err(error) if error.is::<SupersededDefinition>() => {
            output.write_all(Uuid::nil().as_bytes()).await?;
            output.flush().await?;
            Ok(None)
        }
        admitted => admitted.map(Some),
    }
}

/// Private child entry point. Acknowledging the admission is not permission
/// to start inference until the foreground confirms it received the ID.
#[doc(hidden)]
pub async fn worker(data: Option<OsString>) -> Result<()> {
    ensure!(
        !std::io::stdin().is_terminal() && !std::io::stdout().is_terminal(),
        "exit dream requires private pipes"
    );
    let mut input = tokio::io::stdin();
    let length = input.read_u32().await? as usize;
    ensure!(
        length <= MAX_REQUEST,
        "exit dream handoff exceeds size limit"
    );
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes).await?;
    let request: Request = serde_json::from_slice(&bytes)?;
    request.plan.config.validate()?;
    let data = data.context("missing exit dream state path")?;
    let (request, root, state, exclusion, lease, options) =
        tokio::task::spawn_blocking(move || -> Result<_> {
            let (root, state) = request.directories(&std::env::current_dir()?, Path::new(&data))?;
            let exclusion = Arc::new(crate::cli::profiles::exclusion(state.path())?);
            exclusion.verify_directory(&state)?;
            crate::trust::check_state_path(state.path(), &root, Some(&exclusion))?;
            let project = Project::resolve(root.path())?;
            ensure!(
                project.workspace_root().identity() == root.identity(),
                "exit dream workspace changed"
            );
            let lease = project_startup_lease(state.path(), &project)?;
            let mut options = OpenOptions::new(state.path().to_owned(), project.scope());
            options.config = request.plan.config.memory.clone();
            Ok((request, root, Arc::new(state), exclusion, lease, options))
        })
        .await??;
    let scope = options.project_scope.clone();
    let memory = MemoryStore::attach_for_handoff(
        options,
        root.path().to_owned(),
        kuru_platform::running_executable()?,
        &request.generation,
    )
    .await?;

    let mut cancel = None;
    let result = async {
        let id = Uuid::new_v4();
        let mut listener = control::Listener::bind(id)?;
        let admitted = request
            .admit(memory.clone(), &scope, root, &state, exclusion)
            .await;
        let Some(mut harness) = still_owed(admitted, &mut tokio::io::stdout()).await? else {
            return Ok(());
        };
        let ready = async {
            let mut output = tokio::io::stdout();
            output.write_all(id.as_bytes()).await?;
            output.flush().await?;
            ensure!(input.read_u8().await? == 1, "exit dream admission declined");
            output.write_u8(1).await?;
            output.flush().await?;
            Ok(())
        }
        .await;
        if let Err(error) = ready {
            return finish(
                Err(error),
                harness.shutdown(false).await,
                "exit dream admission",
            );
        }
        let token = CancellationToken::new();
        let shutdown = harness.shutdown_controlled(true, &token);
        tokio::pin!(shutdown);
        tokio::select! {
            result = &mut shutdown => result,
            request = listener.receive(id) => {
                token.cancel();
                let result = match shutdown.await {
                    Err(error) if turn_was_cancelled(&error) => Ok(()),
                    result => result,
                };
                match request {
                    Ok(peer) => {
                        cancel = Some(peer);
                        result
                    }
                    Err(error) => finish(Err(error), result, "exit dream"),
                }
            }
        }
    }
    .await;
    let result = finish(result, memory.close().await, "exit dream memory");
    drop(lease);
    if let Some(peer) = cancel {
        control::acknowledge(peer, result.is_ok()).await;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn exit_dream_handoff_rejects_changed_identity_and_competing_session() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir()?;
            let private = tempfile::tempdir()?;
            let root = Arc::new(Directory::open(
                project.path(),
                Privacy::Inherited,
                NameRetention::Movable,
            )?);
            let state = Arc::new(Directory::ensure_private(&private.path().join("state"))?);
            let exclusion = Arc::new(DirectoryExclusion::new(state.path())?);
            let memory = {
                let _spawning = crate::spawn_gate::spawning().await;
                MemoryStore::temporary().await?
            };
            let folder = project.path().join(".kuru/modes");
            std::fs::create_dir_all(&folder)?;
            let source = folder.join("team.toml");
            std::fs::write(
                &source,
                include_str!("../../kuru-docs/public/workshop.toml"),
            )?;
            let config = Config {
                mode: "@workshop".parse()?,
                modes: Config::load(None, project.path(), None)?.modes,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                allow_write: true,
                allow_shell: true,
                mcp: [(
                    "unused".into(),
                    kuru_core::McpConfig {
                        enabled: false,
                        command: Some("unused".into()),
                        env: [("UNUSED".into(), "DONT_FORWARD".into())].into(),
                        ..Default::default()
                    },
                )]
                .into(),
                ..Config::default()
            };
            let mut harness = Harness::new(
                config,
                root.path(),
                memory.clone(),
                Arc::new(kuru_connectors::DemoProvider),
                None,
            )
            .await?;
            let answer = harness.run("Complete one turn").await?;
            let (sender, receiver) = tokio::sync::oneshot::channel();
            shutdown(&mut harness, true, Some(sender), &CancellationToken::new()).await?;
            let plan = receiver.await?;
            ensure!(
                !plan.config.allow_shell && !plan.config.allow_write && plan.config.mcp.is_empty()
            );
            // The worker must run the reviewed bytes, not what is on disk now.
            std::fs::remove_file(source)?;
            let session = plan.session.clone();
            let encoded = serde_json::to_vec(&Request {
                plan,
                workspace: root.identity().to_bytes(),
                state: state.identity().to_bytes(),
                login: None,
                generation: "fixture".into(),
            })?;
            ensure!(!std::str::from_utf8(&encoded)?.contains("DONT_FORWARD"));
            let request = || serde_json::from_slice::<Request>(&encoded).unwrap();
            request().directories(root.path(), state.path())?;
            ensure!(request().directories(private.path(), state.path()).is_err());
            let replacement = Directory::ensure_private(&private.path().join("replacement"))?;
            ensure!(
                request()
                    .directories(root.path(), replacement.path())
                    .is_err()
            );

            let scope = kuru_runtime::project_scope(root.path())?;
            let admit = async |request: Request| {
                request
                    .admit(
                        memory.clone(),
                        &scope,
                        root.clone(),
                        &state,
                        exclusion.clone(),
                    )
                    .await
            };
            let mut changed: serde_json::Value = serde_json::from_slice(&encoded)?;
            changed["plan"]["modes"]["generation"] = "another definition".into();
            let mode = admit(serde_json::from_value(changed)?)
                .await
                .err()
                .context("changed mode accepted")?;
            ensure!(mode.to_string().contains("file.generation"), "{mode}");
            let winner =
                Harness::admit_session(memory.clone(), root.path(), Some(&answer.session)).await?;
            ensure!(winner.matches_session(&session));
            ensure!(
                admit(request()).await.is_err(),
                "concurrent session driver admitted"
            );
            winner.close().await?;
            let mut other_login = request();
            other_login.login = Some([7; 32]);
            let login = admit(other_login)
                .await
                .err()
                .context("replacement login accepted")?;
            ensure!(login.to_string().contains("login changed"));
            let mut unconfirmed = request();
            unconfirmed.plan.config.provider = "responses".into();
            unconfirmed.plan.config.api_key_env = "KURU_MISSING_EXIT_KEY".into();
            unconfirmed.plan.config.api_base = "http://127.0.0.1:9/v1".into();
            let error = admit(unconfirmed)
                .await
                .err()
                .context("unknown destination accepted")?;
            ensure!(
                error.to_string().contains("recipient unconfirmed"),
                "{error:#}"
            );
            memory
                .rename_session(
                    &answer.session,
                    session.lifecycle_generation,
                    "winning rename",
                )
                .await?;
            let stale = admit(request())
                .await
                .err()
                .context("stale session accepted")?;
            ensure!(stale.to_string().contains("session changed"));
            let observed = memory
                .session_catalog_record(&answer.session)
                .await?
                .context("session disappeared")?;
            ensure!(
                observed.label == "winning rename" && observed.head_node_id == session.head_node_id
            );
            memory.close().await?;
            Ok(())
        })
        .await
    }

    /// Two launches of one mode file, and a third that adopted an edited one.
    /// Neither an older plan nor an older exit may put the first one back.
    #[tokio::test]
    async fn exit_dream_never_restores_a_superseded_mode_definition() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir()?;
            let private = tempfile::tempdir()?;
            // An admitted harness requires the canonical workspace.
            let root = Arc::new(Directory::open(
                &project.path().canonicalize()?,
                Privacy::Inherited,
                NameRetention::Movable,
            )?);
            let state = Arc::new(Directory::ensure_private(&private.path().join("state"))?);
            let exclusion = Arc::new(DirectoryExclusion::new(state.path())?);
            let memory = {
                let _spawning = crate::spawn_gate::spawning().await;
                MemoryStore::temporary().await?
            };
            let folder = project.path().join(".kuru/modes");
            std::fs::create_dir_all(&folder)?;
            let example = include_str!("../../kuru-docs/public/workshop.toml");
            let reviewed = |text: &str| -> Result<Config> {
                std::fs::write(folder.join("team.toml"), text)?;
                Ok(Config {
                    mode: "@workshop".parse()?,
                    modes: Config::load(None, project.path(), None)?.modes,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    ..Config::default()
                })
            };
            let launch = async |config: Config| {
                Harness::new(
                    config,
                    root.path(),
                    memory.clone(),
                    Arc::new(kuru_connectors::DemoProvider),
                    None,
                )
                .await
            };
            let first = reviewed(example)?;
            let mut planned = launch(first.clone()).await?;
            planned.run("Complete one turn").await?;
            let mut leaving = launch(first.clone()).await?;
            leaving.run("Complete another turn").await?;
            let (sender, receiver) = tokio::sync::oneshot::channel();
            shutdown(&mut planned, true, Some(sender), &CancellationToken::new()).await?;
            let plan = receiver.await?;

            let edited = reviewed(&example.replace("the smallest change", "one clear change"))?;
            launch(edited.clone()).await?.shutdown(false).await?;
            let adopted = async || -> Result<bool> {
                let stored = kuru_runtime::compare_wording(&memory, root.path(), &edited).await?;
                Ok(stored.stored_pool && stored.changed_parts.is_empty())
            };
            ensure!(adopted().await?, "the edited file was not adopted");

            let request = Request {
                plan,
                workspace: root.identity().to_bytes(),
                state: state.identity().to_bytes(),
                login: None,
                generation: "fixture".into(),
            };
            // The definition changed after the handoff was prepared. The worker
            // says that nothing is owed, and the foreground exits cleanly with
            // its answer still to deliver.
            let (mut to_worker, mut request_in) = tokio::io::duplex(64);
            let (mut to_foreground, mut answer_in) = tokio::io::duplex(64);
            let foreground =
                launch::hand_over(b"request", &mut to_worker, &mut answer_in, &root, &state);
            let worker = async {
                let mut bytes = vec![0; request_in.read_u32().await? as usize];
                request_in.read_exact(&mut bytes).await?;
                let admitted = request
                    .admit(
                        memory.clone(),
                        &kuru_runtime::project_scope(root.path())?,
                        root.clone(),
                        &state,
                        exclusion,
                    )
                    .await;
                still_owed(admitted, &mut to_foreground).await
            };
            let (handed_over, owed) = tokio::try_join!(foreground, worker)?;
            ensure!(adopted().await?, "an older plan restored its definition");
            ensure!(
                handed_over.is_none() && owed.is_none(),
                "an older plan was admitted"
            );

            // The older session still exits cleanly, with nothing to hand over.
            let (sender, receiver) = tokio::sync::oneshot::channel();
            shutdown(&mut leaving, true, Some(sender), &CancellationToken::new()).await?;
            ensure!(receiver.await.is_err(), "an older exit prepared a dream");
            ensure!(adopted().await?, "an older exit restored its definition");
            memory.close().await
        })
        .await
    }
}
