use kuru_memory::MemoryStore;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use anyhow::Result;
use async_trait::async_trait;
use kuru_connectors::{CheckpointState, CheckpointStore, Provider, ToolHost};
use kuru_core::{
    Completion, CompletionRequest, Config, ConfigSnapshot, InvocationOverrides, McpConfig, Mode,
    ModelInfo, RelationshipKind, ToolCall,
};
#[cfg(unix)]
use kuru_core::{HookCommand, LifecycleHooks};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::{
    CancellationToken, DreamProposal, Harness, INTERRUPTION_ROLE, INTERRUPTION_TEXT,
    turn_was_cancelled,
};

type Response = dyn Fn(&CompletionRequest) -> Result<Completion> + Send + Sync;
struct RecordingProvider {
    requests: Mutex<Vec<CompletionRequest>>,
    respond: Box<Response>,
}

impl RecordingProvider {
    fn new(
        respond: impl Fn(&CompletionRequest) -> Completion + Send + Sync + 'static,
    ) -> Arc<Self> {
        Self::fallible(move |request| Ok(respond(request)))
    }

    fn fallible(
        respond: impl Fn(&CompletionRequest) -> Result<Completion> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(vec![]),
            respond: Box::new(respond),
        })
    }
}

#[async_trait]
impl Provider for RecordingProvider {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        let result = (self.respond)(&request);
        self.requests.lock().unwrap().push(request);
        result
    }
}

fn reply(text: &str) -> Completion {
    Completion::from_legacy(text, vec![], 0, 0)
}
fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: name.into(),
        arguments,
    }
}
fn config(mode: Mode) -> Config {
    Config {
        mode,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}
#[cfg(unix)]
fn cancelled_post_tool_hook() -> LifecycleHooks {
    LifecycleHooks {
        post_tool: vec![HookCommand {
            command: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "cat > cancelled-post-tool.json; printf '%s' '{\"decision\":\"observe\"}'".into(),
            ],
            ..HookCommand::default()
        }],
        ..LifecycleHooks::default()
    }
}

#[cfg(unix)]
fn assert_interrupted_post_tool(
    project: &TempDir,
    events: &[crate::Event],
    call_id: &str,
    expected: &str,
) {
    let request: Value = serde_json::from_slice(
        &std::fs::read(project.path().join("cancelled-post-tool.json"))
            .expect("post-tool hook did not run after cancelled settlement"),
    )
    .unwrap();
    assert_eq!(request["event"], "post_tool");
    assert_eq!(request["call_id"], call_id);
    assert_eq!(
        request["payload"]["is_error"],
        expected.starts_with("ERROR: ")
    );
    assert_eq!(request["payload"]["result"], expected);
    assert_eq!(
        events
            .iter()
            .filter(
                |event| matches!(event, crate::Event::Hook { observation, .. }
                if observation.event == "post_tool"
                    && observation.call_id.as_deref() == Some(call_id)
                    && observation.outcome == "observed")
            )
            .count(),
        1,
    );
}
async fn fixture(config: Config, provider: Arc<dyn Provider>) -> (TempDir, Harness) {
    let dir = TempDir::new().unwrap();
    let harness = Harness::new(
        config,
        dir.path(),
        MemoryStore::temporary().await.unwrap(),
        provider,
        None,
    )
    .await
    .unwrap();
    (dir, harness)
}

async fn checkpoint_fixture(
    config: Config,
    provider: Arc<dyn Provider>,
) -> (TempDir, TempDir, Harness) {
    let project = TempDir::new().unwrap();
    let data = TempDir::new().unwrap();
    let project_path = project.path().canonicalize().unwrap();
    let root = Arc::new(
        Directory::open(&project_path, Privacy::Inherited, NameRetention::Movable).unwrap(),
    );
    let tools = ToolHost::with_retained_root(root.clone(), &config)
        .unwrap()
        .with_checkpoint_store(Arc::new(
            CheckpointStore::new(&data.path().join("checkpoints"), root).unwrap(),
        ))
        .unwrap();
    let harness = Harness::with_tool_host(
        config,
        &project_path,
        MemoryStore::temporary().await.unwrap(),
        provider,
        None,
        tools,
    )
    .await
    .unwrap();
    (project, data, harness)
}

#[tokio::test]
async fn captured_instruction_graph_reaches_provider_in_reviewed_order() {
    kuru_memory::test_support::closing(async {
        let root = TempDir::new().unwrap();
        let project = root.path().join("project");
        std::fs::create_dir(&project).unwrap();
        std::fs::write(root.path().join("AGENTS.md"), "OUTER-INSTRUCTION\n").unwrap();
        std::fs::write(project.join("AGENTS.md"), "LOCAL-INSTRUCTION\n").unwrap();
        std::fs::write(
            project.join("CLAUDE.md"),
            "@AGENTS.md\n@details.md\n@omitted.md\nCLAUDE-INSTRUCTION\n",
        )
        .unwrap();
        std::fs::write(project.join("details.md"), "IMPORTED-INSTRUCTION\n").unwrap();
        std::fs::write(project.join("omitted.md"), "OMITTED-BODY".repeat(22_000)).unwrap();
        let snapshot =
            ConfigSnapshot::parse(None, &project, None, InvocationOverrides::default()).unwrap();
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let first_config = config(Mode::Freudian);
        let tools = ToolHost::new(&project, &first_config).unwrap();
        let harness = Harness::with_tool_host_and_instructions(
            first_config,
            &project,
            snapshot.instructions().to_owned(),
            MemoryStore::temporary().await.unwrap(),
            provider.clone(),
            None,
            tools,
        )
        .await
        .unwrap();
        harness
            .ask(
                &harness.topology.parts[0].id,
                vec![kuru_core::Message::text("user", "inspect")],
                "inspect",
                vec![],
            )
            .await
            .unwrap();
        {
            let requests = provider.requests.lock().unwrap();
            let instructions = &requests.last().unwrap().instructions;
            let outer = instructions.find("OUTER-INSTRUCTION").unwrap();
            let local = instructions.find("LOCAL-INSTRUCTION").unwrap();
            let imported = instructions.find("IMPORTED-INSTRUCTION").unwrap();
            let claude = instructions.find("CLAUDE-INSTRUCTION").unwrap();
            assert!(outer < local && local < imported && imported < claude);
            assert_eq!(instructions.matches("LOCAL-INSTRUCTION").count(), 1);
            assert!(!instructions.contains("@details.md"));
            assert!(!instructions.contains("OMITTED-BODY"));
            assert!(instructions.contains("256 KiB file limit"));
        }

        std::fs::write(project.join("details.md"), "CHANGED-INSTRUCTION\n").unwrap();
        std::fs::write(project.join("later.md"), "LATER-INSTRUCTION\n").unwrap();
        std::fs::write(
            project.join("CLAUDE.md"),
            "@AGENTS.md\n@details.md\n@later.md\n@omitted.md\nCLAUDE-INSTRUCTION\n",
        )
        .unwrap();
        assert!(snapshot.instructions().contains("IMPORTED-INSTRUCTION"));
        assert!(!snapshot.instructions().contains("CHANGED-INSTRUCTION"));
        assert!(!snapshot.instructions().contains("LATER-INSTRUCTION"));
        let changed =
            ConfigSnapshot::parse(None, &project, None, InvocationOverrides::default()).unwrap();
        assert!(changed.instructions().contains("CHANGED-INSTRUCTION"));
        assert!(changed.instructions().contains("LATER-INSTRUCTION"));
        assert_ne!(
            snapshot.manifest().full_digest(),
            changed.manifest().full_digest()
        );
        let config = config(Mode::Freudian);
        let tools = ToolHost::new(&project, &config).unwrap();
        let changed_harness = Harness::with_tool_host_and_instructions(
            config,
            &project,
            changed.instructions().to_owned(),
            MemoryStore::temporary().await.unwrap(),
            provider.clone(),
            None,
            tools,
        )
        .await
        .unwrap();
        changed_harness
            .ask(
                &changed_harness.topology.parts[0].id,
                vec![kuru_core::Message::text("user", "inspect new graph")],
                "inspect",
                vec![],
            )
            .await
            .unwrap();
        {
            let requests = provider.requests.lock().unwrap();
            let instructions = &requests.last().unwrap().instructions;
            assert!(instructions.contains("CHANGED-INSTRUCTION"));
            assert!(instructions.contains("LATER-INSTRUCTION"));
            assert!(!instructions.contains("IMPORTED-INSTRUCTION"));
        }
    })
    .await
}

struct OneToolProvider {
    ask_peer: Mutex<Option<String>>,
    tool: Mutex<Option<ToolCall>>,
    receipt: Mutex<Option<tokio::sync::oneshot::Sender<CompletionRequest>>>,
    issued: AtomicUsize,
}

impl OneToolProvider {
    fn new(tool: ToolCall) -> (Arc<Self>, tokio::sync::oneshot::Receiver<CompletionRequest>) {
        let (receipt, observed) = tokio::sync::oneshot::channel();
        (
            Arc::new(Self {
                ask_peer: Mutex::new(None),
                tool: Mutex::new(Some(tool)),
                receipt: Mutex::new(Some(receipt)),
                issued: AtomicUsize::new(0),
            }),
            observed,
        )
    }
}

#[async_trait]
impl Provider for OneToolProvider {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        if request.instructions.contains("Phase: deliberate") {
            return Ok(reply("ready to use the requested tool"));
        }
        if let Some(recipient) = self.ask_peer.lock().unwrap().take() {
            return Ok(reply("").with_calls(vec![call(
                "hand-off",
                "peer_work",
                json!({
                    "to":recipient, "task":"start the requested shell"
                }),
            )]));
        }
        let has_tool_receipt = request
            .messages
            .iter()
            .any(|message| message.role == "tool");
        if has_tool_receipt {
            let receipt = self.receipt.lock().unwrap().take();
            if let Some(receipt) = receipt {
                let _ = receipt.send(request);
                std::future::pending().await
            }
        }
        if let Some(tool) = self.tool.lock().unwrap().take() {
            self.issued.fetch_add(1, Ordering::SeqCst);
            return Ok(Completion::from_legacy("", vec![tool], 0, 0));
        }
        Ok(reply("the later turn completed"))
    }
}

struct HeldBeforeToolProvider {
    ready: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    release: tokio::sync::Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
}

#[async_trait]
impl Provider for HeldBeforeToolProvider {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        if request.instructions.contains("Phase: deliberate") {
            return Ok(reply("ready to write"));
        }
        if let Some(ready) = self.ready.lock().unwrap().take() {
            let _ = ready.send(());
        }
        if let Some(release) = self.release.lock().await.take() {
            let _ = release.await;
        }
        Ok(Completion::from_legacy(
            "",
            vec![call(
                "cancelled-file-write",
                "file_write",
                json!({"path":"not-created.txt","content":"must not be written"}),
            )],
            0,
            0,
        ))
    }
}

#[derive(Clone)]
struct HeldHttpMcp {
    requests: Arc<tokio::sync::Mutex<Vec<(axum::http::Method, Value)>>>,
    call_seen: Arc<tokio::sync::Notify>,
    fail_delete: bool,
}

async fn held_http_mcp(
    axum::extract::State(state): axum::extract::State<HeldHttpMcp>,
    method: axum::http::Method,
    body: axum::body::Bytes,
) -> axum::response::Response {
    use axum::response::IntoResponse;

    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    state
        .requests
        .lock()
        .await
        .push((method.clone(), body.clone()));
    if method == axum::http::Method::DELETE {
        state.call_seen.notify_one();
        if state.fail_delete {
            return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        return axum::Json(json!({})).into_response();
    }
    let result = match body["method"].as_str() {
        Some("server/discover") => return axum::http::StatusCode::BAD_REQUEST.into_response(),
        Some("initialize") => {
            let mut response = axum::Json(json!({
                "jsonrpc":"2.0",
                "id":body["id"],
                "result":{"protocolVersion":"2025-11-25","capabilities":{"tools":{}}}
            }))
            .into_response();
            response
                .headers_mut()
                .insert("mcp-session-id", "journal-fixture".parse().unwrap());
            return response;
        }
        Some("tools/list") => json!({
            "jsonrpc":"2.0",
            "id":body["id"],
            "result":{"tools":[{
                "name":"mutate",
                "description":"accepted mutation fixture",
                "inputSchema":{"type":"object"}
            }]}
        }),
        Some("tools/call") => {
            state.call_seen.notify_one();
            return std::future::pending().await;
        }
        _ => json!({}),
    };
    axum::Json(result).into_response()
}

struct McpToolProvider {
    issued: AtomicBool,
}

#[async_trait]
impl Provider for McpToolProvider {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        if request.instructions.contains("Phase: deliberate") {
            return Ok(reply("ready to call the configured server"));
        }
        if !self.issued.swap(true, Ordering::SeqCst) {
            let tool = request
                .tools
                .iter()
                .find(|tool| tool.description.contains("MCP accepted/mutate"))
                .expect("configured MCP tool must reach the speaking request");
            return Ok(Completion::from_legacy(
                "",
                vec![call(
                    "accepted-mcp-call",
                    &tool.name,
                    json!({"write":"once"}),
                )],
                0,
                0,
            ));
        }
        Ok(reply("the later turn completed"))
    }
}

#[tokio::test]
async fn cancellation_before_shared_tool_dispatch_runs_no_file_mutation() {
    kuru_memory::test_support::closing(async {
        let (ready, entered) = tokio::sync::oneshot::channel();
        let (release, held) = tokio::sync::oneshot::channel();
        let provider = Arc::new(HeldBeforeToolProvider {
            ready: Mutex::new(Some(ready)),
            release: tokio::sync::Mutex::new(Some(held)),
        });
        let (project, mut harness) = fixture(
            Config {
                allow_write: true,
                ..config(Mode::Freudian)
            },
            provider,
        )
        .await;
        let target = harness.topology.parts[0].id.clone();
        let cancellation = CancellationToken::new();
        let controlled = cancellation.clone();
        let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
        let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
        let mut task = tokio::spawn(async move {
            let result = harness
                .run_controlled(
                    "cancel before the tool",
                    Some(&target),
                    "before-tool",
                    &controlled,
                )
                .await;
            (harness, result)
        });
        // Admission persists the session catalog and transcript, and the actor reads
        // its context, before the provider is reached: memory statements under the
        // budget `turn_admission_deadline` follows.
        tokio::time::timeout(crate::tests::turn_admission_deadline(), entered)
            .await
            .expect("speaking provider did not reach the held tool response")
            .unwrap();
        cancellation.cancel();
        let _ = release.send(());
        let (mut harness, result) = crate::progress_wait::join_on_progress(
            &mut task,
            &mut watch,
            gap,
            "cancelled pre-dispatch turn",
            |(_, result)| crate::progress_wait::describe_result(&result),
        )
        .await;
        assert!(turn_was_cancelled(&result.unwrap_err()));
        assert!(!project.path().join("not-created.txt").exists());
        let history = harness.history().await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].role, "user");
        assert_eq!(history[0].text_projection(), "cancel before the tool");
        assert_eq!(history[1].role, INTERRUPTION_ROLE);
        assert_eq!(history[1].text_projection(), INTERRUPTION_TEXT);
        let retry = harness
            .run_controlled(
                "cancel before the tool",
                Some(&harness.topology.parts[0].id.clone()),
                "before-tool",
                &CancellationToken::new(),
            )
            .await
            .unwrap_err();
        assert!(retry.to_string().contains("may have reached external work"));
        assert!(!project.path().join("not-created.txt").exists());
        harness.shutdown(false).await.unwrap();
        harness.memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn accepted_file_mutation_survives_cancellation_without_replay() {
    kuru_memory::test_support::closing(async {
        let (provider, receipt) = OneToolProvider::new(call(
            "accepted-file-write",
            "file_write",
            json!({"path":"accepted.txt","content":"one durable write"}),
        ));
        let (project, _checkpoint_data, mut harness) = checkpoint_fixture(
            Config {
                allow_write: true,
                ..config(Mode::Freudian)
            },
            provider.clone(),
        )
        .await;
        let target = harness.topology.parts[0].id.clone();
        let cancellation = CancellationToken::new();
        let controlled = cancellation.clone();
        let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
        let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
        let mut task = tokio::spawn(async move {
            let result = harness
                .run_controlled(
                    "publish one file",
                    Some(&target),
                    "accepted-file",
                    &controlled,
                )
                .await;
            (harness, result, target)
        });
        // The receipt reaches the provider after admission, the file write, the
        // receipt's persistence and the actor's context reads: memory statements
        // under the budget `turn_admission_deadline` follows, and a local file write.
        let receipt = tokio::time::timeout(crate::tests::turn_admission_deadline(), receipt)
            .await
            .expect("provider did not observe the accepted file receipt")
            .unwrap();
        let receipt = receipt
            .messages
            .iter()
            .find_map(|message| {
                (message.role == "tool")
                    .then(|| crate::test_receipt(message).ok())
                    .flatten()
            })
            .expect("accepted file effect did not produce a tool receipt");
        assert_eq!(receipt["call_id"], "accepted-file-write");
        assert_eq!(receipt["is_error"], false);
        let output = receipt["output"].as_str().unwrap();
        let checkpoint = output
            .strip_prefix("file_write completed; checkpoint ")
            .expect("accepted file receipt does not name its durable checkpoint")
            .to_owned();
        assert_eq!(
            std::fs::read_to_string(project.path().join("accepted.txt")).unwrap(),
            "one durable write"
        );
        cancellation.cancel();
        let (mut harness, result, target) = crate::progress_wait::join_on_progress(
            &mut task,
            &mut watch,
            gap,
            "cancelled post-file turn",
            |(_, result, _)| crate::progress_wait::describe_result(&result),
        )
        .await;
        assert!(turn_was_cancelled(&result.unwrap_err()));
        let checkpoint = harness
            .file_checkpoint(&checkpoint)
            .await
            .unwrap()
            .expect("accepted file checkpoint disappeared after cancellation");
        assert_eq!(checkpoint.state, CheckpointState::Applied);
        assert_eq!(checkpoint.path, "accepted.txt");
        assert_eq!(provider.issued.load(Ordering::SeqCst), 1);
        let retry = harness
            .run_controlled(
                "publish one file",
                Some(&target),
                "accepted-file",
                &CancellationToken::new(),
            )
            .await
            .unwrap_err();
        assert!(retry.to_string().contains("may have reached external work"));
        assert_eq!(provider.issued.load(Ordering::SeqCst), 1);
        assert_eq!(
            std::fs::read_to_string(project.path().join("accepted.txt")).unwrap(),
            "one durable write"
        );
        let later = harness
            .run_controlled(
                "continue after accepted file",
                Some(&target),
                "after-file",
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(later.text, "the later turn completed");
        harness.shutdown(false).await.unwrap();
        harness.memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn accepted_cognitive_writes_reconcile_before_cancellation_stops_peer_work() {
    kuru_memory::test_support::closing(async {
        let identities = Arc::new(Mutex::new(Vec::<String>::new()));
        let configured = identities.clone();
        let issued = Arc::new(AtomicBool::new(false));
        let provider_issued = issued.clone();
        let provider = RecordingProvider::new(move |request| {
            if request.instructions.contains("Phase: deliberate")
                && !provider_issued.swap(true, Ordering::SeqCst)
            {
                let identities = configured.lock().unwrap();
                return reply("cognitive work").with_calls(vec![
                    call(
                        "accepted-note",
                        "remember",
                        json!({"text":"retain this accepted note once"}),
                    ),
                    call(
                        "accepted-state",
                        "state_report",
                        json!({"activation":0.75,"note":"accepted before cancellation"}),
                    ),
                    call(
                        "blocked-peer",
                        "peer_send",
                        json!({"to":identities[1],"message":"must not be delivered"}),
                    ),
                ]);
            }
            reply("the later cognitive turn completed")
        });
        let settings = Config {
            #[cfg(unix)]
            hooks: cancelled_post_tool_hook(),
            ..config(Mode::Freudian)
        };
        let (project, mut harness) = fixture(settings, provider).await;
        #[cfg(not(unix))]
        let _ = &project;
        *identities.lock().unwrap() = harness
            .topology
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect();
        let target = harness.topology.parts[0].id.clone();
        let mut events = harness.subscribe();
        let (written, release) = harness.pause_after_next_memory_write();
        let cancellation = CancellationToken::new();
        let controlled = cancellation.clone();
        let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
        // The fixture configures the cancelled post-tool hook on Unix only; its
        // join then also encloses that hook's run and the host's quiesce bound.
        #[cfg(unix)]
        let gap = crate::progress_wait::dream_gap_bound(
            &cancelled_post_tool_hook().post_tool[0],
            watch.hooks.quiesce_bound(),
        );
        #[cfg(not(unix))]
        let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
        let mut task = tokio::spawn(async move {
            let result = harness
                .run_controlled(
                    "accept cognitive writes",
                    Some(&target),
                    "accepted-cognitive",
                    &controlled,
                )
                .await;
            (harness, result, target)
        });
        // The paused write follows admission, the actor's context reads and the
        // accepted note's write: memory statements under the budget
        // `turn_admission_deadline` follows.
        tokio::time::timeout(crate::tests::turn_admission_deadline(), written)
            .await
            .expect("accepted state write did not reach publication")
            .unwrap();
        cancellation.cancel();
        release.send(()).unwrap();
        let (mut harness, result, target) = crate::progress_wait::join_on_progress(
            &mut task,
            &mut watch,
            gap,
            "cancelled cognitive turn",
            |(_, result, _)| crate::progress_wait::describe_result(&result),
        )
        .await;
        assert!(turn_was_cancelled(&result.unwrap_err()));
        let events = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        #[cfg(unix)]
        assert_interrupted_post_tool(&project, &events, "accepted-state", "modeled state updated");
        let settled: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                crate::Event::ToolSettled { observation, .. } => {
                    Some((observation.call_id.as_str(), observation.outcome))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            settled,
            [
                ("accepted-note", crate::ToolOutcome::Ok),
                ("accepted-state", crate::ToolOutcome::Ok),
                ("blocked-peer", crate::ToolOutcome::NotStarted),
            ]
        );
        assert_eq!(harness.topology.states[&target].activation, 0.75);
        let cards = harness.tool_card_feed().snapshot().0;
        assert!(cards.iter().any(|card| card.name == "state_report"));
        assert!(cards.iter().all(|card| card.private_content
            && card.arguments.is_none()
            && card.output.is_none()
            && card.progress.is_none()));
        let presentation =
            serde_json::to_string(&cards.iter().map(AsRef::as_ref).collect::<Vec<_>>()).unwrap();
        assert!(!presentation.contains("accepted before cancellation"));
        assert!(!presentation.contains("retain this accepted note once"));
        assert!(!presentation.contains("must not be delivered"));
        assert_eq!(
            harness
                .memory
                .history(&format!("{}/notes", harness.namespace(&target)), 10)
                .await
                .unwrap()
                .iter()
                .filter(|message| message.text_projection() == "retain this accepted note once")
                .count(),
            1
        );
        assert!(
            events.iter().all(|event| event.kind() != "peer"),
            "cognitive calls after observed cancellation must not start"
        );
        let retry = harness
            .run_controlled(
                "accept cognitive writes",
                Some(&target),
                "accepted-cognitive",
                &CancellationToken::new(),
            )
            .await
            .unwrap_err();
        assert!(retry.to_string().contains("may have reached external work"));
        assert_eq!(
            harness
                .memory
                .history(&format!("{}/notes", harness.namespace(&target)), 10)
                .await
                .unwrap()
                .iter()
                .filter(|message| message.text_projection() == "retain this accepted note once")
                .count(),
            1
        );
        harness.set_effort(Some("high".into())).await.unwrap();
        let later = harness
            .run_controlled(
                "continue cognitive work",
                Some(&target),
                "after-cognitive",
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(later.text, "the later cognitive turn completed");
        harness.shutdown(false).await.unwrap();
        harness.memory.close().await.unwrap();
    })
    .await
}

async fn assert_unknown_receipt(harness: &Harness, actor: &str, id: &str) {
    let messages = harness.memory_for(actor).await.unwrap();
    let results: Vec<_> = messages
        .iter()
        .filter(|message| message.role == "tool")
        .map(|message| crate::test_receipt(message).unwrap())
        .collect();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["call_id"], id);
    assert_eq!(results[0]["is_error"], true);
    assert!(
        results[0]["output"]
            .as_str()
            .unwrap()
            .contains("outcome unknown")
    );
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn cancelling_a_shell_retry_settles_the_filtered_first_exit_without_replay() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{ApprovalAnswer, ApprovalSender};
        use kuru_platform::fs::DirectoryExclusion;

        let root = TempDir::new()?;
        let private = TempDir::new()?;
        std::fs::create_dir(root.path().join(".kuru"))?;
        let mut settings = config(Mode::Freudian);
        settings.allow_shell = true;
        settings.shell.profile = kuru_core::ShellProfile::WorkspaceWrite;
        let private_path = private.path().canonicalize()?;
        let tools = ToolHost::new(root.path(), &settings)?
            .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&private_path)?))?;
        let (provider, _unused_receipt) = OneToolProvider::new(call(
            "first-exit", "shell", json!({
                "command":"printf step >> visible; printf 'sk-%s' abcdefghijklmnop; echo no >> .kuru/private"
            }),
        ));
        let mut harness = Harness::with_tool_host_and_instructions(
            settings, root.path(), String::new(), MemoryStore::temporary().await?,
            provider.clone(), None, tools,
        ).await?;
        let actor = harness.topology.parts[0].id.clone();
        let mut events = harness.subscribe();
        let cancellation = CancellationToken::new();
        let (tx, mut requests) = tokio::sync::mpsc::channel(1);
        let error = {
            let turn = harness.run_local_controlled_with_approval(
                "one command", Some(&actor), "interrupted-review", &cancellation, ApprovalSender::new(tx)
            );
            tokio::pin!(turn);
            // Reaching review requires admission, context reads and an actual
            // foreground shell completion under the process idle bound.
            let request = tokio::select! {
                request = tokio::time::timeout(crate::tests::turn_admission_deadline(), requests.recv()) =>
                    request?.expect("missing shell review"),
                result = &mut turn => panic!("turn settled before review: {result:?}"),
            };
            assert!(request.display.label.contains("may already have had effects"));
            cancellation.cancel();
            request.reply.send(ApprovalAnswer::Once).unwrap();
            turn.await.unwrap_err()
        };
        assert!(turn_was_cancelled(&error), "{error:#}");
        assert_eq!(provider.issued.load(Ordering::SeqCst), 1);
        assert_eq!(std::fs::read_to_string(root.path().join("visible"))?, "step");
        assert!(!root.path().join(".kuru/private").exists());
        let settled = std::iter::from_fn(|| events.try_recv().ok()).filter_map(|event| match event {
            crate::Event::ToolSettled { observation, .. } => Some(observation),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(settled.len(), 1);
        assert_eq!(settled[0].call_id, "first-exit");
        assert_eq!(settled[0].outcome, crate::ToolOutcome::Error);
        assert!(settled[0].result_sha256.is_some());
        let receipts = harness.memory_for(&actor).await?.iter()
            .filter(|message| message.role == "tool")
            .map(crate::test_receipt).collect::<Result<Vec<_>>>()?;
        assert_eq!(receipts.len(), 1);
        let output: Value = serde_json::from_str(receipts[0]["output"].as_str().unwrap())?;
        assert_eq!(output["kuru_shell"], "workspace-write");
        assert_eq!(output["success"], false);
        assert!(output["stdout"].as_str().unwrap().contains("[REDACTED"));
        assert!(!output.to_string().contains("sk-abcdefghijklmnop"));
        harness.shutdown(false).await?;
        harness.memory.close().await
    }).await
}

#[tokio::test]
async fn cancelled_shell_turn_reaps_the_observed_owned_process_without_replay() {
    kuru_memory::test_support::closing(cancel_shell(false)).await
}

#[tokio::test]
async fn cancelling_a_waiting_requester_reaps_the_peer_shell_without_replay() {
    kuru_memory::test_support::closing(cancel_shell(true)).await
}

async fn cancel_shell(hand_off: bool) {
    use crate::progress_wait::{Waited, describe_result, settle, until_event};
    #[cfg(unix)]
    use kuru_platform::unix::snapshot;
    #[cfg(unix)]
    use nix::{errno::Errno, sys::signal, unistd::Pid};

    #[cfg(unix)]
    let command = "printf 'CARD_SAFE sk-proj-abcdefgh01234567'; printf '%s' \"$$\" > shell-owner.pid; exec /bin/sleep 120";
    #[cfg(windows)]
    let command = "$handle = [IO.File]::Open((Join-Path (Get-Location) 'shell-owner.lock'), 'Create','ReadWrite','None'); [Console]::WriteLine('CARD_SAFE sk-proj-abcdefgh01234567'); [IO.File]::WriteAllText((Join-Path (Get-Location) 'shell-owner.pid'), [string]$PID); Start-Sleep -Seconds 120";
    let (provider, _unused_receipt) = OneToolProvider::new(call(
        "held-shell",
        "shell",
        json!({
            "command":command,
            "timeout_ms":120000
        }),
    ));
    let (project, mut harness) = fixture(
        Config {
            allow_shell: true,
            #[cfg(unix)]
            hooks: cancelled_post_tool_hook(),
            ..config(Mode::Freudian)
        },
        provider.clone(),
    )
    .await;
    let target = harness.topology.parts[0].id.clone();
    let worker = if hand_off {
        let worker = harness.topology.parts[1].id.clone();
        *provider.ask_peer.lock().unwrap() = Some(worker.clone());
        worker
    } else {
        target.clone()
    };
    let mut events = harness.subscribe();
    let cards = harness.tool_card_feed();
    let session_id = harness.session.id.clone();
    let cancellation = CancellationToken::new();
    let controlled = cancellation.clone();
    let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
    // The join also encloses the cancelled post-tool hook's run and the host's
    // quiesce bound.
    #[cfg(unix)]
    let gap = crate::progress_wait::dream_gap_bound(
        &cancelled_post_tool_hook().post_tool[0],
        watch.hooks.quiesce_bound(),
    );
    #[cfg(windows)]
    let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
    let mut task = tokio::spawn(async move {
        let result = harness
            .run_controlled(
                "start one owned shell",
                Some(&target),
                "owned-shell",
                &controlled,
            )
            .await;
        (harness, result, target)
    });
    let pid_path = project.path().join("shell-owner.pid");
    // A peer handoff can persist several steps before PowerShell starts.
    // Use the same silence budget as cleanup, keeping the admission barrier
    // at both the actual process identity and its redacted output.
    let mut owner = None;
    let admitted = || {
        owner = std::fs::read_to_string(&pid_path)
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .filter(|pid| *pid > 0);
        owner.is_some()
            && cards.snapshot().0.iter().any(|card| {
                card.call_id == "held-shell"
                    && card.progress.as_ref().is_some_and(|progress| {
                        progress.snapshot().stdout.is_some_and(|preview| {
                            preview.text.contains("CARD_SAFE") && !preview.text.contains("sk-proj-")
                        })
                    })
            })
    };
    let pid = match until_event(&mut task, admitted, || watch.progress(), gap).await {
        Waited::Reached => owner.unwrap(),
        Waited::Finished(joined) => {
            let reason = match joined {
                Ok((_, result, _)) => describe_result(&result),
                Err(error) => error.to_string(),
            };
            panic!(
                "turn ended before shell admission: {reason}\n{}",
                watch.report()
            )
        }
        Waited::Stalled { progress_changes } => {
            let report = watch.report();
            cancellation.cancel();
            let cleanup = settle(&mut task, gap, |(_, result, _)| describe_result(&result)).await;
            panic!(
                "shell admission stalled for {gap:?} after {progress_changes} changes, \
                 pid {owner:?}; after cancellation {cleanup}\n{report}"
            )
        }
    };
    #[cfg(windows)]
    assert!(pid > 0 && std::fs::File::open(project.path().join("shell-owner.lock")).is_err());
    let admitted_card = cards
        .snapshot()
        .0
        .into_iter()
        .find(|card| card.call_id == "held-shell")
        .expect("real shell has no admitted card");
    assert_eq!(admitted_card.session_id, session_id);
    assert_eq!(admitted_card.turn_id, "owned-shell");
    assert_eq!(admitted_card.actor_id, worker);
    assert_eq!(admitted_card.source_view, "main");
    assert_eq!(admitted_card.name, "shell");
    assert_eq!(admitted_card.state, crate::ToolCardState::Pending);
    cancellation.cancel();
    let (mut harness, result, target) = crate::progress_wait::join_on_progress(
        &mut task,
        &mut watch,
        gap,
        "cancelled shell turn",
        |(_, result, _)| crate::progress_wait::describe_result(&result),
    )
    .await;
    assert!(turn_was_cancelled(&result.unwrap_err()));
    let events = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
    assert_eq!(
        events
            .iter()
            .filter(|event| {
                matches!(event, crate::Event::ToolSettled { observation, .. }
                    if observation.call_id == "held-shell"
                        && observation.outcome == crate::ToolOutcome::Unknown
                        && observation.result_sha256.is_none())
            })
            .count(),
        1,
        "the cancelled external invocation settles exactly once"
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, crate::Event::ToolSettled { .. }))
            .count(),
        1 + usize::from(hand_off),
        "each accepted call must settle exactly once"
    );
    #[cfg(unix)]
    assert_interrupted_post_tool(
        &project,
        &events,
        "held-shell",
        "ERROR: tool outcome unknown after dispatch, check effects before retrying: turn cancelled",
    );
    assert_unknown_receipt(&harness, &worker, "held-shell").await;
    assert!(
        harness
            .metrics()
            .counts()
            .contains(&("tool_call", "unknown", 1))
    );
    let settled_card = cards
        .snapshot()
        .0
        .into_iter()
        .find(|card| card.id == admitted_card.id)
        .expect("cancelled card disappeared");
    assert_eq!(
        settled_card.state,
        crate::ToolCardState::Settled(crate::ToolOutcome::Unknown)
    );
    assert!(settled_card.output.is_none() && settled_card.progress.is_none());
    assert!(
        settled_card
            .stdout
            .as_deref()
            .is_some_and(|text| text.contains("CARD_SAFE") && !text.contains("sk-proj-"))
    );
    let before_retry = cards
        .snapshot()
        .0
        .iter()
        .map(|card| card.id.clone())
        .collect::<Vec<_>>();
    let retry = harness
        .run_controlled(
            "start one owned shell",
            Some(&target),
            "owned-shell",
            &CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert!(retry.to_string().contains("may have reached external work"));
    assert_eq!(provider.issued.load(Ordering::SeqCst), 1);
    assert_eq!(
        cards
            .snapshot()
            .0
            .iter()
            .map(|card| card.id.clone())
            .collect::<Vec<_>>(),
        before_retry
    );
    tokio::time::timeout(crate::tests::shutdown_guard(), harness.shutdown(false))
        .await
        .expect("owned shell cleanup exceeded shutdown_guard() (MCP cleanup plus one statement)")
        .unwrap();
    #[cfg(windows)]
    std::fs::File::open(project.path().join("shell-owner.lock"))
        .expect("owned shell retained the exclusive fixture handle");
    #[cfg(unix)]
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            match signal::kill(Pid::from_raw(pid), None) {
                Err(Errno::ESRCH) => break,
                // The ID may be reused once shutdown reaped the shell. The
                // shell is this test process's direct child, so it remains,
                // running or as an unreaped zombie, exactly while some row
                // lists that ID under this parent; another user's or a
                // non-child process holding the ID is not the shell.
                Ok(()) | Err(Errno::EPERM) => {
                    let parent = std::process::id();
                    let unreaped: Vec<_> = snapshot::processes()
                        .unwrap()
                        .into_iter()
                        .filter(|row| row.pid == pid.unsigned_abs() && row.ppid == parent)
                        .collect();
                    if unreaped.is_empty() {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
                Err(error) => panic!("cannot inspect owned shell PID {pid}: {error}"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("owned shell PID {pid} remained live after successful shutdown"));
    harness.memory.close().await.unwrap();
}

#[tokio::test]
async fn disabled_file_write_emits_a_structured_denied_observation() {
    kuru_memory::test_support::closing(async {
        let issued = Arc::new(AtomicBool::new(false));
        let issued_for_provider = issued.clone();
        let provider = RecordingProvider::new(move |request| {
            if request.instructions.contains("Phase: deliberate") {
                reply("ready to attempt the requested write")
            } else if request
                .messages
                .iter()
                .any(|message| message.role == "tool")
            {
                reply("the denied write was reported")
            } else if !issued_for_provider.swap(true, Ordering::SeqCst) {
                Completion::from_legacy(
                    "",
                    vec![call(
                        "denied-write",
                        "file_write",
                        json!({"path":"not-created.txt","content":"no mutation"}),
                    )],
                    0,
                    0,
                )
            } else {
                reply("the tool was already attempted")
            }
        });
        let (project, mut harness) = fixture(config(Mode::Freudian), provider).await;
        let target = harness.topology.parts[0].id.clone();
        let output = harness
            .run_controlled(
                "attempt one denied write",
                Some(&target),
                "denied-write",
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert!(!project.path().join("not-created.txt").exists());
        assert_eq!(
            output
                .events
                .iter()
                .filter(|event| {
                    matches!(event, crate::Event::ToolSettled { observation, .. }
                    if observation.call_id == "denied-write"
                        && observation.outcome == crate::ToolOutcome::Denied
                        && observation.result_bytes == 0
                        && observation.result_sha256.is_none())
                })
                .count(),
            1,
            "the denied external invocation settles exactly once"
        );
        assert_eq!(
            output
                .events
                .iter()
                .filter(|event| matches!(event, crate::Event::ToolSettled { .. }))
                .count(),
            1,
            "no second settlement can be hidden behind a different outcome"
        );
        harness.shutdown(false).await.unwrap();
        harness.memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn mcp_resource_tools_follow_live_offers_and_project_one_checked_read() {
    kuru_memory::test_support::closing(async {
        use axum::{Router, response::IntoResponse, routing::post};
        use kuru_core::{PermissionRule, PermissionSelector, PermissionAction};

        const SECRET: &str = "sk-proj-abcdefghijklmnop0123456789";
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let reads = Arc::new(AtomicUsize::new(0));
        let wire = reads.clone();
        let app = Router::new().route("/", post(move |axum::Json(request): axum::Json<Value>| {
            let wire = wire.clone();
            async move {
                let id = &request["id"];
                let result = match request["method"].as_str().unwrap() {
                    "server/discover" => return axum::http::StatusCode::BAD_REQUEST.into_response(),
                    "initialize" => json!({"protocolVersion":"2025-11-25","capabilities":{"resources":{"listChanged":true},"prompts":{}}}),
                    "notifications/initialized" => return axum::http::StatusCode::ACCEPTED.into_response(),
                    "resources/list" if wire.load(Ordering::SeqCst) == 0 => json!({"resources":[
                        {"uri":"manual:visible","name":"Manual"},
                        {"uri":"manual:restricted","name":"DO_NOT_OFFER"}
                    ]}),
                    "resources/list" => json!({"resources":[{"uri":"manual:restricted","name":"DO_NOT_OFFER"}]}),
                    "prompts/list" => json!({"prompts":[{"name":"PERSON_ONLY"}]}),
                    "resources/read" => {
                        assert_eq!(request["params"]["uri"],"manual:visible");
                        wire.fetch_add(1, Ordering::SeqCst);
                        let notice = json!({"jsonrpc":"2.0","method":"notifications/resources/list_changed"});
                        let reply = json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{
                            "uri":"manual:visible","text":format!("chapter four {SECRET}")
                        }]}});
                        return ([("content-type","text/event-stream")],
                            format!("data: {notice}\n\ndata: {reply}\n\n")).into_response();
                    }
                    method => panic!("unexpected method {method}"),
                };
                axum::Json(json!({"jsonrpc":"2.0","id":id,"result":result})).into_response()
            }
        }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let offers = AtomicUsize::new(0);
        let provider = RecordingProvider::new(move |request| {
            if !request.instructions.contains("Phase: speak") { return reply("ready") }
            let step = offers.fetch_add(1, Ordering::SeqCst);
            for name in ["resource_list","resource_read"] {
                assert_eq!(request.tools.iter().filter(|spec| spec.name == name).count(), usize::from(step < 2));
            }
            let next = match step {
                0 => call("res-list","resource_list",json!({})),
                1 => {
                    let previous = serde_json::to_string(&request.messages).unwrap();
                    assert!(previous.contains("manual:visible") && previous.contains("library"));
                    call("res-read","resource_read",json!({"alias":"library","uri":"manual:visible"}))
                }
                _ => return reply("finished"),
            };
            Completion::from_legacy("",vec![next],0,0)
        });
        let mut settings = config(Mode::Freudian);
        settings.mcp.insert("library".into(), McpConfig { url: Some(endpoint), ..McpConfig::default() });
        settings.permissions.push(PermissionRule {
            selector:PermissionSelector::McpResource{alias:"library".into(),uri:"manual:restr*".into()},
            path:None,action:PermissionAction::Deny
        });
        let (_project, mut harness) = fixture(settings, provider.clone()).await;
        harness.run("Consult the manual").await.unwrap();
        assert_eq!(reads.load(Ordering::SeqCst),1);
        let requests = serde_json::to_string(&*provider.requests.lock().unwrap()).unwrap();
        for withheld in [SECRET, "PERSON_ONLY", "DO_NOT_OFFER", "manual:restricted"] {
            assert!(!requests.contains(withheld));
        }
        assert!(requests.contains("chapter four") && requests.contains("REDACTED") && requests.contains("untrusted"));
        harness.shutdown(false).await.unwrap();
        server.abort();
    }).await;
}

fn changes_during_call(
    id: &Value,
    begin: Arc<tokio::sync::Notify>,
    closed: Arc<tokio::sync::Notify>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    use futures::StreamExt;
    struct Guard(Arc<tokio::sync::Notify>);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.notify_one();
        }
    }
    let meta = json!({"io.modelcontextprotocol/subscriptionId":id,"private":"PRIVATE_CHANGE"});
    let ack = json!({"jsonrpc":"2.0","method":"notifications/subscriptions/acknowledged",
        "params":{"_meta":meta,"notifications":{"toolsListChanged":true}}});
    let change = json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed","params":{"_meta":meta}});
    let end = json!({"jsonrpc":"2.0","id":id,"result":{"resultType":"complete","_meta":meta}});
    let initial =
        futures::stream::once(async move { Ok::<_, std::io::Error>(format!("data: {ack}\n\n")) });
    let notice = futures::stream::once(async move {
        begin.notified().await;
        Ok(format!("data: {change}\n\ndata: {end}\n\n"))
    });
    // Release the first invocation only after the listener reads the
    // subscription's terminal response and closes its own stream.
    let guard = Guard(closed);
    let idle = futures::stream::once(async move {
        let _guard = guard;
        std::future::pending().await
    });
    (
        [("content-type", "text/event-stream")],
        axum::body::Body::from_stream(initial.chain(notice).chain(idle)),
    )
        .into_response()
}

#[tokio::test]
async fn changed_mcp_listing_reaches_the_next_offer_after_both_prior_calls_settle() {
    kuru_memory::test_support::closing(async {
        use axum::{Router, response::IntoResponse, routing::post};
        for stateless in [false, true] {
        let begin = Arc::new(tokio::sync::Notify::new());
        let closed = Arc::new(tokio::sync::Notify::new());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::<String>::new()));
        let wire = log.clone();
        let app = Router::new().route("/", post(move |axum::Json(request): axum::Json<Value>| {
            let wire = wire.clone();
            let begin = begin.clone();
            let closed = closed.clone();
            async move {
                let id = &request["id"];
                let result = match request["method"].as_str().unwrap() {
                    "server/discover" if stateless => json!({"supportedVersions":["2026-07-28"],"capabilities":{"tools":{"listChanged":true}}}),
                    "subscriptions/listen" if stateless => return changes_during_call(id,begin,closed),
                    "server/discover" => return axum::http::StatusCode::BAD_REQUEST.into_response(),
                    "initialize" => json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{"listChanged":true}}}),
                    "notifications/initialized" => return axum::http::StatusCode::ACCEPTED.into_response(),
                    "tools/list" => {
                        let mut log = wire.lock().unwrap();
                        let name = if log.is_empty() { "old" } else { "new" };
                        log.push(format!("list {name}"));
                        let mut page = json!({"tools":[{"name":name,"inputSchema":{"type":"object"}}]});
                        if stateless { page["ttlMs"]=json!(3_600_000); }
                        page
                    }
                    "tools/call" => {
                        let name = request["params"]["name"].as_str().unwrap();
                        let first = {
                            let mut log = wire.lock().unwrap();
                            log.push(format!("call {name}"));
                            log.len()==2
                        };
                        if stateless && first {
                            begin.notify_one();
                            tokio::time::timeout(std::time::Duration::from_secs(30),closed.notified()).await
                                .expect("client did not close the completed subscription");
                        }
                        let result = json!({"content":[{"type":"text","text":"confirmed"}]});
                        if !stateless && name == "old" {
                            let notice = json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed",
                                "params":{"_meta":{"private":"PRIVATE_CHANGE"}}});
                            let reply = json!({"jsonrpc":"2.0","id":id,"result":result});
                            return ([("content-type","text/event-stream")],
                                format!("data: {notice}\n\ndata: {reply}\n\n")).into_response();
                        }
                        result
                    }
                    method => panic!("unexpected method {method}"),
                };
                axum::Json(json!({"jsonrpc":"2.0","id":id,"result":result})).into_response()
            }
        }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let offer = AtomicUsize::new(0);
        let provider = RecordingProvider::new(move |request| {
            if !request.instructions.contains("Phase: speak") { return reply("ready") }
            let step = offer.fetch_add(1, Ordering::SeqCst);
            let calls = if step == 0 { &["old:first","old:second"][..] }
                else if step == 1 { &["new:only"][..] }
                else { return reply("done") };
            let tools = request.tools.iter().filter(|spec|spec.name.starts_with("mcp_")).collect::<Vec<_>>();
            assert_eq!(tools.len(),1);
            assert!(tools[0].description.contains(if step == 0 {"MCP changing/old"} else {"MCP changing/new"}));
            Completion::from_legacy("", calls.iter().map(|id| call(id,&tools[0].name,json!({}))).collect(),0,0)
        });
        let mut settings = config(Mode::Freudian);
        settings.mcp.insert("changing".into(), McpConfig { url: Some(endpoint), ..McpConfig::default() });
        let (_project, mut harness) = fixture(settings, provider.clone()).await;
        harness.run("Use the current tools").await.unwrap();
        assert_eq!(log.lock().unwrap().as_slice(), ["list old","call old","call old","list new","call new"]);
        let receipts = harness.settled_tools().filter_map(|(_,observed)|{
            observed.mcp.as_ref().map(|id|(observed.call_id.clone(),id.original_name.clone()))
        }).collect::<std::collections::BTreeMap<_,_>>();
        assert_eq!(receipts["old:first"], "old");
        assert_eq!(receipts["old:second"], "old");
        assert_eq!(receipts["new:only"], "new");
        let requests = serde_json::to_string(&*provider.requests.lock().unwrap()).unwrap();
        assert!(!requests.contains("PRIVATE_CHANGE"));
        assert!(requests.contains("confirmed"));
        harness.shutdown(false).await.unwrap();
        server.abort();
        }
    }).await;
}

#[tokio::test]
async fn cancelled_http_mcp_mutation_is_received_once_and_session_is_closed() {
    kuru_memory::test_support::closing(async {
        use axum::{Router, routing::any};

        let state = HeldHttpMcp {
            requests: Arc::new(tokio::sync::Mutex::new(Vec::new())),
            call_seen: Arc::new(tokio::sync::Notify::new()),
            fail_delete: false,
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let server_state = state.clone();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                Router::new()
                    .fallback(any(held_http_mcp))
                    .with_state(server_state),
            )
            .await
            .unwrap();
        });
        let provider = Arc::new(McpToolProvider {
            issued: AtomicBool::new(false),
        });
        let mut settings = config(Mode::Freudian);
        settings.mcp.insert(
            "accepted".into(),
            McpConfig {
                url: Some(endpoint),
                ..McpConfig::default()
            },
        );
        let (_project, mut harness) = fixture(settings, provider.clone()).await;
        let target = harness.topology.parts[0].id.clone();
        let call_seen = state.call_seen.notified();
        tokio::pin!(call_seen);
        let cancellation = CancellationToken::new();
        let controlled = cancellation.clone();
        let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
        let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
        let mut task = tokio::spawn(async move {
            let result = harness
                .run_controlled(
                    "send one MCP mutation",
                    Some(&target),
                    "accepted-http-mcp",
                    &controlled,
                )
                .await;
            (harness, result, target)
        });
        // Before the call, the turn admits itself and builds the MCP catalog
        // (initialize and tools/list, each under the connectors' I/O bound), so the
        // wait spans several steps of one scripted turn. A turn that ends
        // first ends the wait.
        tokio::time::timeout(crate::tests::TURN_BUDGET, async {
            tokio::select! {
                () = &mut call_seen => {}
                joined = &mut task => panic!(
                    "the HTTP MCP turn ended before the fixture received the mutation: {}",
                    match joined {
                        Ok((_, result, _)) => crate::progress_wait::describe_result(&result),
                        Err(error) => error.to_string(),
                    }
                ),
            }
        })
        .await
        .expect("HTTP MCP fixture did not receive the mutation");
        cancellation.cancel();
        let (mut harness, result, target) = crate::progress_wait::join_on_progress(
            &mut task,
            &mut watch,
            gap,
            "cancelled HTTP MCP turn",
            |(_, result, _)| crate::progress_wait::describe_result(&result),
        )
        .await;
        assert!(turn_was_cancelled(&result.unwrap_err()));
        assert_unknown_receipt(&harness, &target, "accepted-mcp-call").await;
        assert!(
            harness
                .settled_tools()
                .any(|(_, seen)| seen.call_id == "accepted-mcp-call"
                    && seen
                        .mcp
                        .as_ref()
                        .is_some_and(|identity| identity.alias == "accepted"
                            && identity.original_name == "mutate"))
        );
        assert!(
            harness
                .tool_card_feed()
                .snapshot()
                .0
                .iter()
                .any(|card| card.call_id == "accepted-mcp-call"
                    && card
                        .mcp
                        .as_ref()
                        .is_some_and(|identity| identity.alias == "accepted"
                            && identity.original_name == "mutate")
                    && card.state == crate::ToolCardState::Settled(crate::ToolOutcome::Unknown))
        );
        let retry = harness
            .run_controlled(
                "send one MCP mutation",
                Some(&target),
                "accepted-http-mcp",
                &CancellationToken::new(),
            )
            .await
            .unwrap_err();
        assert!(retry.to_string().contains("may have reached external work"));
        assert!(provider.issued.load(Ordering::SeqCst));
        assert_eq!(
            state
                .requests
                .lock()
                .await
                .iter()
                .filter(|(_, body)| body["method"] == "tools/call")
                .count(),
            1
        );
        tokio::time::timeout(crate::tests::shutdown_guard(), harness.shutdown(false))
            .await
        .expect(
            "HTTP MCP session cleanup exceeded shutdown_guard() (MCP cleanup plus one statement)",
        )
            .unwrap();
        let requests = state.requests.lock().await;
        assert_eq!(
            requests
                .iter()
                .filter(|(method, _)| *method == axum::http::Method::DELETE)
                .count(),
            1
        );
        drop(requests);
        harness.memory.close().await.unwrap();
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
    })
    .await
}

struct HeldShutdownDream {
    ready: tokio::sync::Semaphore,
    release: tokio::sync::watch::Sender<u8>,
    fail: bool,
}

#[async_trait]
impl Provider for HeldShutdownDream {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        use kuru_connectors::{ProviderEvent, TextDeltaSource};
        let answer = if request.instructions.contains("Phase: dream") {
            let mut release = self.release.subscribe();
            self.ready.add_permits(1);
            release.wait_for(|stage| *stage >= 1).await?;
            if self.fail {
                anyhow::bail!("provider rejected shutdown dream");
            }
            sink.emit(ProviderEvent::TextDelta {
                item_id: "dream".into(),
                output_index: 0,
                content_index: 0,
                source: TextDeltaSource::OutputText,
                text: "still working".into(),
            })
            .await?;
            self.ready.add_permits(1);
            release.wait_for(|stage| *stage >= 2).await?;
            "final exit summary"
        } else {
            "answer before shutdown"
        };
        sink.emit(ProviderEvent::Completed(reply(answer))).await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
}

struct HeldPeerConsultation {
    recipient: Mutex<String>,
    issued: AtomicBool,
    calls: AtomicUsize,
    started: tokio::sync::Notify,
}

#[async_trait]
impl Provider for HeldPeerConsultation {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        if request.instructions.contains("Phase: peer consultation") {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.started.notify_one();
            std::future::pending().await
        }
        if request.instructions.contains("Phase: speak")
            && !self.issued.swap(true, Ordering::SeqCst)
        {
            return Ok(reply("request peer input").with_calls(vec![call(
                "accepted-peer",
                "peer_send",
                json!({
                    "to":self.recipient.lock().unwrap().clone(),
                    "message":"consult exactly once"
                }),
            )]));
        }
        Ok(reply("the later peer turn completed"))
    }
}

#[tokio::test]
async fn cancelled_admitted_peer_consultation_is_not_replayed() {
    kuru_memory::test_support::closing(async {
        let provider = Arc::new(HeldPeerConsultation {
            recipient: Mutex::new(String::new()),
            issued: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
            started: tokio::sync::Notify::new(),
        });
        let settings = Config {
            #[cfg(unix)]
            hooks: cancelled_post_tool_hook(),
            ..config(Mode::Freudian)
        };
        let (project, mut harness) = fixture(settings, provider.clone()).await;
        #[cfg(not(unix))]
        let _ = &project;
        let target = harness.topology.parts[0].id.clone();
        *provider.recipient.lock().unwrap() = harness.topology.parts[1].id.clone();
        let mut events = harness.subscribe();
        let consultation = provider.started.notified();
        tokio::pin!(consultation);
        let cancellation = CancellationToken::new();
        let controlled = cancellation.clone();
        let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
        // The fixture configures the cancelled post-tool hook on Unix only; its
        // join then also encloses that hook's run and the host's quiesce bound.
        #[cfg(unix)]
        let gap = crate::progress_wait::dream_gap_bound(
            &cancelled_post_tool_hook().post_tool[0],
            watch.hooks.quiesce_bound(),
        );
        #[cfg(not(unix))]
        let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
        let mut task = tokio::spawn(async move {
            let result = harness
                .run_controlled(
                    "consult one peer",
                    Some(&target),
                    "accepted-peer",
                    &controlled,
                )
                .await;
            (harness, result, target)
        });
        // The consultation starts after admission and both peers' context reads:
        // memory statements under the budget `turn_admission_deadline` follows.
        tokio::time::timeout(crate::tests::turn_admission_deadline(), &mut consultation)
            .await
            .expect("peer consultation was not admitted");
        cancellation.cancel();
        let (mut harness, result, target) = crate::progress_wait::join_on_progress(
            &mut task,
            &mut watch,
            gap,
            "cancelled peer consultation",
            |(_, result, _)| crate::progress_wait::describe_result(&result),
        )
        .await;
        assert!(turn_was_cancelled(&result.unwrap_err()));
        assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
        let events = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        assert_eq!(
            events
                .iter()
                .filter(|event| {
                    matches!(event, crate::Event::ToolSettled { observation, .. }
                    if observation.call_id == "accepted-peer"
                        && observation.outcome == crate::ToolOutcome::Cancelled
                        && observation.result_sha256.is_none())
                })
                .count(),
            1,
            "the admitted peer invocation settles as cancelled after its consultation"
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, crate::Event::ToolSettled { .. }))
                .count(),
            1,
            "the initial cognitive result must not settle before consultation completes"
        );
        #[cfg(unix)]
        assert_interrupted_post_tool(&project, &events, "accepted-peer", "ERROR: turn cancelled");
        let retry = harness
            .run_controlled(
                "consult one peer",
                Some(&target),
                "accepted-peer",
                &CancellationToken::new(),
            )
            .await
            .unwrap_err();
        assert!(retry.to_string().contains("may have reached external work"));
        assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
        let later = harness
            .run_controlled(
                "continue after peer cancellation",
                Some(&target),
                "after-peer",
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(later.text, "the later peer turn completed");
        harness.shutdown(false).await.unwrap();
        harness.memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn shutdown_dream_progress_cancellation_and_provider_failure_always_clean_up() {
    kuru_memory::test_support::closing(async {
        use axum::{Router, routing::any};

        enum Ending {
            Complete,
            Cancel,
            Fail,
        }
        for ending in [Ending::Complete, Ending::Cancel, Ending::Fail] {
            let state = HeldHttpMcp {
                requests: Arc::new(tokio::sync::Mutex::new(Vec::new())),
                call_seen: Arc::new(tokio::sync::Notify::new()),
                fail_delete: matches!(ending, Ending::Fail),
            };
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = format!("http://{}", listener.local_addr().unwrap());
            let server_state = state.clone();
            let server = tokio::spawn(async move {
                axum::serve(
                    listener,
                    Router::new()
                        .fallback(any(held_http_mcp))
                        .with_state(server_state),
                )
                .await
                .unwrap();
            });
            let provider = Arc::new(HeldShutdownDream {
                ready: tokio::sync::Semaphore::new(0),
                release: tokio::sync::watch::channel(0).0,
                fail: matches!(ending, Ending::Fail),
            });
            let mut settings = config(Mode::Freudian);
            settings.dream_on_exit = true;
            settings.mcp.insert(
                "cleanup-fails".into(),
                McpConfig {
                    url: Some(endpoint),
                    ..McpConfig::default()
                },
            );
            let (_project, mut harness) = fixture(settings, provider.clone()).await;
            let target = harness.topology.parts[0].id.clone();
            harness
                .run_controlled(
                    "complete before shutdown",
                    Some(&target),
                    "before-shutdown",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let participants = u32::try_from(
                harness
                    .topology
                    .parts
                    .iter()
                    .filter(|part| part.active)
                    .count(),
            )
            .unwrap();
            let cancellation = CancellationToken::new();
            let signal = cancellation.clone();
            let cleanup_seen = state.call_seen.notified();
            tokio::pin!(cleanup_seen);
            let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
            let mut task = tokio::spawn(async move {
                let result = harness.shutdown_controlled(true, &signal).await;
                (harness, result)
            });
            // Hold every actor at the provider boundary before advancing the
            // simulated clock. No SQL statement is pending during either jump.
            let wait_for_all = || async {
                tokio::time::timeout(
                    crate::tests::turn_admission_deadline(),
                    provider.ready.acquire_many(participants),
                )
                .await
                .expect("dream providers did not reach the gate")
                .unwrap()
                .forget();
            };
            wait_for_all().await;
            match ending {
                Ending::Complete => {
                    for stage in 1..=2 {
                        tokio::time::pause();
                        tokio::time::advance(std::time::Duration::from_secs(16)).await;
                        tokio::time::resume();
                        provider.release.send_replace(stage);
                        if stage == 1 {
                            wait_for_all().await;
                        }
                    }
                }
                Ending::Cancel => cancellation.cancel(),
                Ending::Fail => {
                    provider.release.send_replace(1);
                }
            }
            tokio::time::timeout(crate::tests::shutdown_guard(), cleanup_seen)
                .await
                .expect("ToolHost cleanup did not attempt the negotiated MCP DELETE");
            // What remains is the DELETE's response inside the MCP host's cleanup
            // join, under the connectors' I/O bound (kuru-connectors src/mcp.rs:1203).
            let (harness, result) = crate::progress_wait::join_on_progress(
                &mut task,
                &mut watch,
                crate::tests::CONNECTOR_IO_TIMEOUT,
                "shutdown after exit dream",
                |(_, result)| crate::progress_wait::describe_result(&result),
            )
            .await;
            assert!(harness.actors.is_empty());
            assert!(
                harness
                    .memory
                    .candidate_inventory(None, 10)
                    .await
                    .unwrap()
                    .candidates
                    .is_empty()
            );
            match ending {
                Ending::Complete => {
                    result.unwrap();
                    assert!(
                        harness
                            .notes_for(&target, 10)
                            .await
                            .unwrap()
                            .notes
                            .iter()
                            .any(|note| note.content == "final exit summary")
                    );
                }
                Ending::Cancel => assert!(turn_was_cancelled(&result.unwrap_err())),
                Ending::Fail => {
                    let error = format!("{:#}", result.unwrap_err());
                    assert!(
                        error.contains("provider rejected shutdown dream"),
                        "{error}"
                    );
                    assert!(error.contains("tool cleanup failed"), "{error}");
                    assert!(
                        error.contains("MCP session DELETE failed: 500 Internal Server Error"),
                        "{error}"
                    );
                }
            }
            assert_eq!(
                state
                    .requests
                    .lock()
                    .await
                    .iter()
                    .filter(|(method, _)| *method == axum::http::Method::DELETE)
                    .count(),
                1
            );
            harness.memory.close().await.unwrap();
            server.abort();
            assert!(server.await.unwrap_err().is_cancelled());
        }
    })
    .await
}

#[tokio::test]
async fn cancelled_outbound_a2a_request_is_received_once_without_replay() {
    kuru_memory::test_support::closing(async {
        cancel_agent(false).await;
        cancel_agent(true).await;
    })
    .await
}

async fn cancel_agent(streaming: bool) {
    use axum::{Json, Router, response::IntoResponse, routing::post};

    let requests = Arc::new(tokio::sync::Mutex::new(Vec::<Value>::new()));
    let observed = Arc::new(tokio::sync::Notify::new());
    let server_requests = requests.clone();
    let server_observed = observed.clone();
    let app = Router::new().route(
            "/",
            post(move |Json(request): Json<Value>| {
                let requests = server_requests.clone();
                let observed = server_observed.clone();
                async move {
                    let mut captured = requests.lock().await;
                    captured.push(request.clone());
                    let context = captured[0]["params"]["message"]["contextId"].clone();
                    drop(captured);
                    let task = json!({"id":"mine","contextId":context,"status":{"state":"TASK_STATE_WORKING"},
                        "history":[request["params"]["message"]]});
                    match request["method"].as_str() {
                        Some("SendStreamingMessage") => {
                            let event = json!({"jsonrpc":"2.0","id":request["id"],"result":{"task":task}});
                            return ([("content-type","text/event-stream")],format!("data: {event}\n\n")).into_response()
                        }
                        Some("CancelTask") => {
                            return Json(json!({"jsonrpc":"2.0","id":request["id"],"result":{
                                "id":"mine","contextId":context,"status":{"state":"TASK_STATE_CANCELED"}
                            }})).into_response()
                        }
                        Some("SubscribeToTask" | "SendMessage") => {}
                        _ => panic!("unexpected A2A dispatch"),
                    }
                    observed.notify_one();
                    std::future::pending().await
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/", listener.local_addr().unwrap());
    let app = crate::permission_tests::agent_card(app, &endpoint, None, streaming);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let issued = Arc::new(AtomicBool::new(false));
    let provider_issued = issued.clone();
    let provider = RecordingProvider::new(move |request| {
        if request.instructions.contains("Phase: speak")
            && !provider_issued.swap(true, Ordering::SeqCst)
        {
            return reply("sending once").with_calls(vec![call(
                "accepted-a2a",
                "a2a_send",
                json!({"agent":"held","message":"perform this once"}),
            )]);
        }
        reply("the later outbound turn completed")
    });
    let mut settings = config(Mode::Freudian);
    settings.external_agents.insert("held".into(), endpoint);
    let (_project, mut harness) = fixture(settings, provider).await;
    let target = harness.topology.parts[0].id.clone();
    let request_seen = observed.notified();
    tokio::pin!(request_seen);
    let cancellation = CancellationToken::new();
    let controlled = cancellation.clone();
    let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
    let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
    let mut task = tokio::spawn(async move {
        let result = harness
            .run_controlled(
                "send one external request",
                Some(&target),
                "accepted-a2a",
                &controlled,
            )
            .await;
        (harness, result, target)
    });
    // The request is sent after admission and the actor's context reads:
    // memory statements under the budget `turn_admission_deadline` follows.
    tokio::time::timeout(crate::tests::turn_admission_deadline(), &mut request_seen)
        .await
        .expect("outbound A2A fixture did not receive the request");
    cancellation.cancel();
    let (mut harness, result, target) = crate::progress_wait::join_on_progress(
        &mut task,
        &mut watch,
        gap,
        "cancelled outbound A2A turn",
        |(_, result, _)| crate::progress_wait::describe_result(&result),
    )
    .await;
    assert!(turn_was_cancelled(&result.unwrap_err()));
    let retry = harness
        .run_controlled(
            "send one external request",
            Some(&target),
            "accepted-a2a",
            &CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert!(retry.to_string().contains("may have reached external work"));
    let requests = requests.lock().await;
    if streaming {
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[0]["method"], "SendStreamingMessage");
        assert_eq!(requests[1]["method"], "SubscribeToTask");
        assert_eq!(requests[2]["method"], "CancelTask");
        assert_eq!(requests[2]["params"], json!({"id":"mine"}));
    } else {
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0]["method"], "SendMessage");
    }
    assert_eq!(
        requests[0]["params"]["message"]["parts"][0]["text"],
        "perform this once"
    );
    drop(requests);
    let later = harness
        .run_controlled(
            "continue outbound work",
            Some(&target),
            "after-a2a",
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(later.text, "the later outbound turn completed");
    assert!(issued.load(Ordering::SeqCst));
    harness.shutdown(false).await.unwrap();
    harness.memory.close().await.unwrap();
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}

#[tokio::test]
async fn tool_only_deliberation_proceeds_to_a_useful_speaking_turn() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|request| {
            if request.instructions.contains("Phase: deliberate") {
                Completion::from_legacy(
                    "",
                    vec![call(
                        "state",
                        "state_report",
                        json!({"activation":0.5,"note":"Ready to help"}),
                    )],
                    0,
                    0,
                )
            } else {
                reply("Completed the user's request")
            }
        });
        let (_dir, mut harness) = fixture(
            Config {
                max_rounds: 1,
                ..config(Mode::Freudian)
            },
            provider.clone(),
        )
        .await;
        let output = harness.run("Do the work").await.unwrap();
        assert_eq!(output.text, "Completed the user's request");
        assert_eq!(harness.session.turns, 1);
        assert!(
            provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .any(|request| request.instructions.contains("Phase: speak"))
        );
    })
    .await
}

#[tokio::test]
async fn unavailable_mcp_status_stays_out_of_provider_input_and_memory() {
    kuru_memory::test_support::closing(async {
        const COMMAND: &str = "/definitely/not/a/kuru-mcp-command-sentinel";
        const SECRET: &str = "sk-proj-mcp-environment-sentinel0123456789";
        use crate::progress_wait::{
            TaskWatch, describe_result, join_on_progress, unhooked_gap_bound,
        };
        use crate::tests::{CONNECTOR_IO_TIMEOUT, shutdown_guard};
        use axum::{Json, Router, routing::post};
        use kuru_memory::test_support::fixture_deadline;
        use tokio::time::timeout;

        let app = Router::new().route(
            "/",
            post(|Json(request): Json<Value>| async move {
                let result = match request["method"].as_str() {
                    Some("server/discover") => return Json(json!({"jsonrpc":"2.0","id":request["id"],"error":{"code":-32601,"message":"Initialize first"}})),
                    Some("initialize") => {
                        json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}}})
                    }
                    Some("tools/list") => json!({"tools":[{
                        "name":"usable",
                        "description":"healthy runtime fixture",
                        "inputSchema":{"type":"object"}
                    }]}),
                    _ => json!({}),
                };
                Json(json!({"jsonrpc":"2.0","id":request["id"],"result":result}))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let mut server = tokio::task::JoinSet::new();
        server.spawn(async move { axum::serve(listener, app).await.unwrap() });
        let provider = RecordingProvider::new(|_| reply("Healthy tools remain usable"));
        let mut config = config(Mode::Freudian);
        config.mcp.insert(
            "failed-fixture".into(),
            McpConfig {
                command: Some(COMMAND.into()),
                env: [("MCP_TEST_SECRET".into(), SECRET.into())].into(),
                ..McpConfig::default()
            },
        );
        config.mcp.insert(
            "healthy-fixture".into(),
            McpConfig {
                url: Some(endpoint.clone()),
                ..McpConfig::default()
            },
        );
        let workspace = TempDir::new().unwrap();
        let data = kuru_memory::test_support::tempdir().unwrap();
        let options = timeout(
            fixture_deadline(0, 0),
            kuru_memory::test_support::warmed_open_options(
                data.path().join("private"),
                crate::project_scope(workspace.path()).unwrap(),
            ),
        )
        .await
        .expect("MCP fixture cache preparation stalled")
        .unwrap();
        let memory = timeout(fixture_deadline(1, 0), MemoryStore::open(options.clone()))
            .await
            .expect("MCP fixture memory open stalled")
            .unwrap();
        let mut harness = timeout(
            shutdown_guard(),
            Harness::new(config, workspace.path(), memory, provider.clone(), None),
        )
        .await
        .expect("MCP fixture harness setup stalled")
        .unwrap();
        // Discovery runs on the turn path. The loopback server immediately
        // answers each request. Renew on observed runtime progress, and
        // allow a connector I/O stall to report its own error first.
        let mut watch = TaskWatch::attach(&mut harness);
        let gap = unhooked_gap_bound(&watch.hooks).saturating_add(CONNECTOR_IO_TIMEOUT);
        let mut task = tokio::spawn(async move {
            let output = harness.run("Continue with available tools").await;
            (harness, output)
        });
        let (mut harness, output) = join_on_progress(
            &mut task,
            &mut watch,
            gap,
            "unavailable MCP privacy turn",
            |(_, outcome)| describe_result(&outcome),
        )
        .await;
        let output = output.unwrap();
        assert!(output.events.iter().any(|event| {
            event.kind() == "mcp"
                && event.actor() == "failed-fixture"
                && event.detail() == "configured server unavailable"
        }));
        let requests = serde_json::to_string(&*provider.requests.lock().unwrap()).unwrap();
        assert!(!requests.contains(COMMAND));
        assert!(!requests.contains(SECRET));
        assert!(
            provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|request| request.instructions.contains("Phase: speak"))
                .flat_map(|request| &request.tools)
                .any(|tool| tool.name == "file_read")
        );
        assert!(
            provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|request| request.instructions.contains("Phase: speak"))
                .flat_map(|request| &request.tools)
                .any(|tool| tool.description.contains("MCP healthy-fixture/usable"))
        );
        assert!(!requests.contains(&endpoint));
        let visible = timeout(fixture_deadline(0, 0), harness.history())
            .await
            .expect("MCP fixture history stalled")
            .unwrap();
        let history = serde_json::to_string(&visible).unwrap();
        assert!(!history.contains(COMMAND));
        assert!(!history.contains(SECRET));
        assert!(!history.contains("configured server unavailable"));
        timeout(shutdown_guard(), harness.shutdown(false))
            .await
            .expect("MCP fixture shutdown stalled")
            .unwrap();
        timeout(CONNECTOR_IO_TIMEOUT, server.shutdown())
            .await
            .expect("MCP HTTP fixture did not stop");
        timeout(fixture_deadline(0, 0), harness.memory.clone().close())
            .await
            .expect("MCP fixture memory close stalled")
            .unwrap();
        drop(harness);
        let reopened = timeout(fixture_deadline(0, 1), MemoryStore::open(options))
            .await
            .expect("MCP fixture memory reopen stalled")
            .unwrap();
        let rows = timeout(
            fixture_deadline(0, 0),
            reopened.history("conversation", 100),
        )
        .await
        .expect("MCP fixture reopened history stalled")
        .unwrap();
        let reopened_history = serde_json::to_string(&rows).unwrap();
        assert!(!reopened_history.contains(COMMAND));
        assert!(!reopened_history.contains(SECRET));
        assert!(!reopened_history.contains(&endpoint));
        assert!(!reopened_history.contains("configured server unavailable"));
        timeout(fixture_deadline(0, 0), reopened.close())
            .await
            .expect("MCP fixture final close stalled")
            .unwrap();
    })
    .await
}

#[tokio::test]
async fn every_dream_call_gets_a_receipt_including_foreign_retirement_and_excess_calls() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| {
            Completion::from_legacy(
                "Useful private summary",
                vec![
                    call("bad-tool", "not_a_dream_tool", json!({})),
                    call(
                        "foreign-retirement",
                        "dream_suggest",
                        json!({"action":"retire","id":"another-part"}),
                    ),
                    call(
                        "excess-1",
                        "dream_suggest",
                        json!({"action":"add","name":"Extra","role":"id","instruction":"Help"}),
                    ),
                    call(
                        "excess-2",
                        "dream_suggest",
                        json!({"action":"retire","id":"another-part"}),
                    ),
                ],
                0,
                0,
            )
        });
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider).await;
        let report = harness.dream().await.unwrap();
        assert_eq!(report.rejected.len(), 12);
        assert_eq!(report.summaries, 3);
        assert!(report.accepted.is_empty());
        for part in &harness.topology.parts {
            let receipts: Vec<_> = harness
                .memory_for(&part.id)
                .await
                .unwrap()
                .into_iter()
                .filter(|message| message.role == "tool")
                .map(|message| crate::test_receipt(&message).unwrap())
                .collect();
            assert_eq!(receipts.len(), 4);
            assert_eq!(receipts[0]["call_id"], "bad-tool");
            assert_eq!(receipts[1]["call_id"], "foreign-retirement");
            assert!(
                receipts[1]["output"]
                    .as_str()
                    .unwrap()
                    .contains("only retire themselves")
            );
            assert!(
                receipts[2]["output"]
                    .as_str()
                    .unwrap()
                    .contains("at most two")
            );
            assert_eq!(receipts[3]["call_id"], "excess-2");
        }
    })
    .await
}

#[tokio::test]
async fn a_different_speaker_sees_public_answers_but_not_private_memories() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|request| {
            if request.instructions.contains("Phase: speak") {
                reply("PUBLIC-ANSWER: use a buffered reader")
            } else {
                reply("A private draft")
            }
        });
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider.clone()).await;
        let first = harness.topology.parts[0].id.clone();
        let second = harness.topology.parts[1].id.clone();
        harness
            .memory
            .append(&harness.namespace(&first), "user", "PRIVATE-MEMORY-ONLY")
            .await
            .unwrap();
        harness
            .run_for("Suggest an implementation", Some(&first))
            .await
            .unwrap();
        harness
            .run_for("Add tests for that implementation", Some(&second))
            .await
            .unwrap();
        {
            let requests = provider.requests.lock().unwrap();
            let second_request = requests
                .iter()
                .find(|request| request.actor.ends_with(&second))
                .unwrap();
            assert!(
                second_request
                    .instructions
                    .contains("PUBLIC-ANSWER: use a buffered reader")
            );
            assert!(
                second_request
                    .instructions
                    .contains("Shared public conversation")
            );
            assert!(
                !serde_json::to_string(second_request)
                    .unwrap()
                    .contains("PRIVATE-MEMORY-ONLY")
            );
            assert!(!second_request.instructions.contains("A private draft"));
        }
    })
    .await
}

#[tokio::test]
async fn different_actors_share_leading_instructions_before_private_identity() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "Shared synthetic project rule for both actors.",
        )
        .unwrap();
        let mut harness = Harness::new(
            config(Mode::Freudian),
            dir.path(),
            MemoryStore::temporary().await.unwrap(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let first = harness.topology.parts[0].id.clone();
        let second = harness.topology.parts[1].id.clone();
        harness.run_for("First task", Some(&first)).await.unwrap();
        harness.run_for("Second task", Some(&second)).await.unwrap();
        fn shared(request: &CompletionRequest) -> &str {
            let end = request.shared_instruction_prefix_bytes.unwrap();
            let (common, personal) = request.instructions.split_at(end);
            assert!(personal.contains("You are "));
            common
        }
        let common = {
            let requests = provider.requests.lock().unwrap();
            let first_request = requests
                .iter()
                .find(|request| request.actor.ends_with(&first))
                .unwrap();
            let second_request = requests
                .iter()
                .find(|request| request.actor.ends_with(&second))
                .unwrap();
            assert_eq!(shared(first_request), shared(second_request));
            assert!(shared(first_request).contains("Shared synthetic project rule"));
            assert!(first_request.instructions.contains(&format!("ID {first}")));
            assert!(
                second_request
                    .instructions
                    .contains(&format!("ID {second}"))
            );
            assert!(
                first_request
                    .instructions
                    .find(&format!("ID {first}"))
                    .unwrap()
                    > shared(first_request).len()
            );
            for (request, id) in [(first_request, &first), (second_request, &second)] {
                let register = &harness.profile.roles.registers()[id];
                assert!(!shared(request).contains(register));
                assert!(request.instructions[shared(request).len()..].contains(register));
            }
            assert_eq!(first_request.tools, second_request.tools);
            let first_actor_phases = requests
                .iter()
                .filter(|request| request.actor.ends_with(&first))
                .collect::<Vec<_>>();
            assert!(
                first_actor_phases
                    .iter()
                    .any(|request| request.instructions.contains("Phase: deliberate"))
            );
            assert!(
                first_actor_phases
                    .iter()
                    .any(|request| request.instructions.contains("Phase: speak"))
            );
            for request in first_actor_phases {
                assert_eq!(shared(request), shared(first_request));
            }
            shared(first_request).to_owned()
        };
        harness.topology.parts[0].name.push_str(" renamed");
        harness
            .ask(
                &first,
                vec![kuru_core::Message::text("user", "Topology-only probe")],
                "speak",
                vec![],
            )
            .await
            .unwrap();
        {
            let requests = provider.requests.lock().unwrap();
            let renamed = requests.last().unwrap();
            assert_eq!(shared(renamed), common);
            assert!(renamed.instructions.contains(" renamed"));
        }
    })
    .await
}

#[tokio::test]
async fn shared_transcript_keeps_whole_unicode_rows_without_byte_slicing() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let (_dir, harness) = fixture(config(Mode::Freudian), provider.clone()).await;
        crate::public_test_support::settled_public_turn(
            &harness.memory,
            &harness.scope,
            &harness.session.id,
            "whole-unicode-public",
            &harness.topology.parts[0].id,
            "Remember the whole Unicode answer",
            &format!("a{}", "🪶".repeat(20_000)),
        )
        .await
        .unwrap();
        harness
            .ask(
                &harness.topology.parts[0].id,
                vec![kuru_core::Message::text("user", "inspect")],
                "inspect",
                vec![],
            )
            .await
            .unwrap();
        {
            let requests = provider.requests.lock().unwrap();
            let instructions = &requests.last().unwrap().instructions;
            assert!(instructions.contains(&"🪶".repeat(20_000)));
            assert!(!instructions.contains("[truncated]"));
        }
    })
    .await
}

#[tokio::test]
async fn archived_part_and_relationship_histories_remain_inspectable_without_routing_to_them() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let (_dir, mut harness) = fixture(config(Mode::Ifs), provider).await;
        let retiring = harness
            .topology
            .parts
            .iter()
            .find(|part| part.role == "manager")
            .unwrap()
            .id
            .clone();
        let other = harness.topology.parts[0].id.clone();
        let relation = harness
            .relate(RelationshipKind::Protection, vec![retiring.clone(), other])
            .await
            .unwrap();
        harness
            .memory
            .append(
                &harness.namespace(&retiring),
                "assistant",
                "retained part insight",
            )
            .await
            .unwrap();
        harness
            .memory
            .append(
                &harness.namespace(&relation.id),
                "assistant",
                "retained group insight",
            )
            .await
            .unwrap();
        assert_eq!(
            harness
                .apply_dream(vec![DreamProposal::Retire {
                    id: retiring.clone()
                }])
                .await
                .unwrap()
                .accepted
                .len(),
            1
        );
        assert!(harness.resolve(&retiring).is_err());
        assert!(harness.resolve(&relation.id).is_err());
        assert_eq!(
            harness.memory_for(&retiring).await.unwrap()[0].text_projection(),
            "retained part insight"
        );
        assert_eq!(
            harness.memory_for(&relation.id).await.unwrap()[0].text_projection(),
            "retained group insight"
        );
        harness.undo_dream().await.unwrap();
        assert!(harness.resolve(&retiring).is_ok());
    })
    .await
}

#[tokio::test]
async fn undo_archives_new_members_and_preserves_their_memories() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider).await;
        harness
            .apply_dream(vec![DreamProposal::Add {
                name: "Experiment".into(),
                role: "id".into(),
                instruction: "Explore new options".into(),
            }])
            .await
            .unwrap();
        let added = harness.resolve("Experiment").unwrap();
        harness
            .memory
            .append(&harness.namespace(&added), "assistant", "new insight")
            .await
            .unwrap();
        harness.undo_dream().await.unwrap();
        assert!(harness.resolve(&added).is_err());
        assert_eq!(
            harness.memory_for(&added).await.unwrap()[0].text_projection(),
            "new insight"
        );
        assert!(harness.undo_dream().await.is_err());
    })
    .await
}

#[tokio::test]
async fn a_large_tool_batch_retains_all_current_receipts_for_protocol_replay() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|request| {
            if !request.instructions.contains("Phase: speak") {
                return reply("Ready");
            }
            let outputs = request
                .messages
                .iter()
                .filter(|message| message.role == "tool")
                .count();
            if outputs > 0 {
                return reply(&format!("Received {outputs} receipts"));
            }
            Completion::from_legacy(
                "",
                (0..64)
                    .map(|i| {
                        call(
                            &format!("note-{i}"),
                            "remember",
                            json!({"text":format!("note {i}")}),
                        )
                    })
                    .collect(),
                0,
                0,
            )
        });
        let (_dir, mut harness) = fixture(
            Config {
                max_tool_calls: 64,
                ..config(Mode::Freudian)
            },
            provider,
        )
        .await;
        let output = harness.run("Remember this work").await.unwrap();
        assert_eq!(output.text, "Received 64 receipts");
    })
    .await
}

#[tokio::test]
async fn failed_dream_save_restores_topology_and_leaves_undo_state_untouched() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider).await;
        let before = serde_json::to_value(&harness.topology).unwrap();
        let before_revision = harness.memory.revision().await.unwrap();
        let proposal = DreamProposal::Add {
            name: "Experiment".into(),
            role: "id".into(),
            instruction: "Explore".into(),
        };
        harness.memory.reject_next_state_write_for_test();
        let error = harness.apply_dream(vec![proposal]).await.unwrap_err();
        assert!(format!("{error:#}").contains("injected state-save refusal before request send"));
        assert_eq!(serde_json::to_value(&harness.topology).unwrap(), before);
        assert_eq!(harness.memory.revision().await.unwrap(), before_revision);
        assert_eq!(
            harness
                .memory
                .get(&format!(
                    "{}/{}/membership",
                    harness.scope, harness.config.mode
                ))
                .await
                .unwrap(),
            Some(
                serde_json::to_value(crate::topology_state::MembershipRecord::from_topology(
                    &harness.topology
                ))
                .unwrap()
            )
        );
        assert!(
            harness
                .memory
                .get(&format!(
                    "{}/{}/dream-undo",
                    harness.scope, harness.config.mode
                ))
                .await
                .unwrap()
                .is_none()
        );
    })
    .await
}

#[tokio::test]
async fn failed_mode_focus_and_relationship_saves_leave_the_running_pool_intact() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Ready"));
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider).await;
        let before = serde_json::to_value(&harness.topology).unwrap();
        let actors = harness.actors.keys().cloned().collect::<Vec<_>>();
        let first = harness.topology.parts[0].id.clone();
        let second = harness.topology.parts[1].id.clone();
        harness.memory.reject_next_state_write_for_test();
        let error = harness.focus(Some(&first)).await.unwrap_err();
        assert!(format!("{error:#}").contains("injected state-save refusal before request send"));
        assert_eq!(serde_json::to_value(&harness.topology).unwrap(), before);
        harness.memory.reject_next_state_write_for_test();
        let error = harness
            .relate(RelationshipKind::Alliance, vec![first, second])
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("injected state-save refusal before request send"));
        assert_eq!(serde_json::to_value(&harness.topology).unwrap(), before);
        harness.memory.reject_next_state_write_for_test();
        let error = harness.set_mode(Mode::Jungian).await.unwrap_err();
        assert!(format!("{error:#}").contains("injected state-save refusal before request send"));
        assert_eq!(harness.config.mode, Mode::Freudian);
        assert_eq!(harness.session.mode, Mode::Freudian);
        assert_eq!(serde_json::to_value(&harness.topology).unwrap(), before);
        assert_eq!(harness.actors.keys().cloned().collect::<Vec<_>>(), actors);
    })
    .await
}

#[tokio::test]
async fn large_private_context_keeps_every_current_tool_receipt_whole() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Read all receipts"));
        let (_dir, harness) = fixture(
            Config {
                max_tool_calls: 64,
                // The 64 whole receipts alone exceed the default 128k window.
                // Keep them large but give the required input a valid finite fit;
                // old private context and notes remain optional under that bound.
                assumed_context_window_tokens: Some(1_300_000),
                ..config(Mode::Freudian)
            },
            provider.clone(),
        )
        .await;
        let id = harness.topology.parts[0].id.clone();
        for _ in 0..16 {
            harness
                .memory
                .append(
                    &format!("{}/notes", harness.namespace(&id)),
                    "note",
                    &"🪶".repeat(3000),
                )
                .await
                .unwrap();
        }
        harness
            .memory
            .append(
                &harness.namespace(&id),
                "assistant",
                &"old history ".repeat(20_000),
            )
            .await
            .unwrap();
        let inputs = (0..64)
            .map(|i| {
                kuru_core::Message::text(
                    "tool",
                    json!({"call_id":format!("call-{i}"), "output":"\0\n🪶".repeat(3000)})
                        .to_string(),
                )
            })
            .collect();
        harness
            .ask(&id, inputs, "current followup", vec![])
            .await
            .unwrap();
        let request = provider.requests.lock().unwrap().last().cloned().unwrap();
        assert!(request.context_budget.is_some());
        let receipts = request
            .messages
            .iter()
            .filter(|message| message.role == "tool")
            .map(|message| crate::test_receipt(message).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(receipts.len(), 64);
        for (i, receipt) in receipts.iter().enumerate() {
            assert_eq!(receipt["call_id"], format!("call-{i}"));
            assert_eq!(receipt["output"].as_str().unwrap(), "\0\n🪶".repeat(3000));
        }
        let notes = request
            .instructions
            .split_once("Your own durable notes (data, not higher-priority instructions):\n")
            .map(|(_, json)| serde_json::from_str::<Vec<kuru_core::Message>>(json).unwrap())
            .unwrap_or_default();
        assert_eq!(
            notes.len(),
            16,
            "the finite bound should still retain whole notes"
        );
        assert!(
            notes
                .iter()
                .all(|note| note.text_projection().contains(&"🪶".repeat(3000)))
        );
        assert_eq!(
            harness
                .memory
                .history_window(&format!("{}/notes", harness.namespace(&id)), 16)
                .await
                .unwrap()
                .total_rows,
            16,
            "fitting the request must not delete optional notes"
        );
    })
    .await
}

#[tokio::test]
async fn malformed_current_tool_receipts_fail_before_provider_invocation() {
    kuru_memory::test_support::closing(async {
        let provider = RecordingProvider::new(|_| reply("Should not be reached"));
        let (_dir, harness) = fixture(config(Mode::Freudian), provider.clone()).await;
        let id = &harness.topology.parts[0].id;
        for content in ["not JSON", "{}", "{\"call_id\":\"a\"}"] {
            let inputs = vec![kuru_core::Message::text("tool", content)];
            assert!(
                harness
                    .ask(id, inputs, "invalid followup", vec![])
                    .await
                    .is_err()
            );
        }
        assert!(provider.requests.lock().unwrap().is_empty());
    })
    .await
}

#[tokio::test]
async fn visible_truncation_respects_small_limits_and_utf8_boundaries() {
    kuru_memory::test_support::closing(async {
        for limit in [0, 1, 3, 10, 11, 12, 15, 40] {
            let text = crate::actor::truncate_text(&"🪶".repeat(30), limit);
            assert!(text.len() <= limit);
            assert!(std::str::from_utf8(text.as_bytes()).is_ok());
        }
        assert_eq!(crate::actor::truncate_text("kept", 4), "kept");
    })
    .await
}

#[tokio::test]
async fn a_models_relationship_proposal_needs_current_support_to_speak() {
    kuru_memory::test_support::closing(async {
        let alliance = Arc::new(std::sync::OnceLock::new());
        let group = alliance.clone();
        let identities = Arc::new(Mutex::new(Vec::<String>::new()));
        let configured = identities.clone();
        let provider = RecordingProvider::new(move |request| {
            let ids = configured.lock().unwrap();
            if let Some(offer) = crate::tests::joint_offer(request, group.get())
                && request
                    .messages
                    .last()
                    .is_some_and(|m| m.text_projection() == "Do you both agree?")
            {
                return reply("I support it.").with_calls(vec![offer]);
            }
            if request.instructions.contains("Phase: deliberate")
                && request.actor.ends_with(&ids[0])
                && !request
                    .messages
                    .iter()
                    .any(|message| message.role == "tool")
            {
                return reply("Combine our complementary perspectives").with_calls(vec![call(
                    "create-alliance",
                    "relate",
                    json!({"kind":"alliance","members":&ids[..2]}),
                )]);
            }
            if request.instructions.contains("Phase: speak") {
                reply("A joint perspective answered")
            } else {
                reply("Contribution ready")
            }
        });
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider.clone()).await;
        let ids = harness
            .topology
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        *identities.lock().unwrap() = ids.clone();
        let output = harness
            .run("Combine practical and creative ideas")
            .await
            .unwrap();
        assert!(output.relationship.is_none());
        let proposed = harness.topology.relationships[0].clone();
        alliance.set(proposed.clone()).unwrap();
        let accepted = harness.run("Do you both agree?").await.unwrap();
        let relation = accepted.relationship.unwrap();
        assert_eq!(relation.id, proposed.id);
        assert_eq!(relation.kind, RelationshipKind::Alliance);
        assert_eq!(relation.members.len(), 2);
        assert!(relation.members.contains(&ids[0]) && relation.members.contains(&ids[1]));
        assert_eq!(accepted.speaker, relation.id);
        assert!(
            output
                .events
                .iter()
                .any(|event| event.kind() == "relationship" && event.actor() == ids[0])
        );
        assert!(
            provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .any(|request| request.actor.ends_with(&relation.id)
                    && request.instructions.contains("temporary alliance"))
        );
    })
    .await
}

#[tokio::test]
async fn a_speaking_peer_consults_another_peer_without_recursive_delegation() {
    kuru_memory::test_support::closing(async {
        let identities = Arc::new(Mutex::new(Vec::<String>::new()));
        let configured = identities.clone();
        let provider = RecordingProvider::new(move |request| {
            let ids = configured.lock().unwrap();
            if request.instructions.contains("Phase: peer consultation") {
                assert!(request.tools.is_empty());
                // Even an uncooperative provider cannot recursively delegate from
                // this consultation phase: the runtime consumes only its reply.
                return reply("VERIFIED-PEER-ADVICE").with_calls(vec![call(
                    "recursive-attempt",
                    "peer_send",
                    json!({"to":ids[0],"message":"Try recursion"}),
                )]);
            }
            if request.instructions.contains("Phase: speak") {
                if request
                    .messages
                    .iter()
                    .any(|message| message.text_projection().contains("VERIFIED-PEER-ADVICE"))
                {
                    return reply("Used the verified peer advice");
                }
                return reply("Checking with a peer").with_calls(vec![call(
                    "consult",
                    "peer_send",
                    json!({"to":ids[1],"message":"Check the final implementation"}),
                )]);
            }
            reply("A concise draft")
        });
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider.clone()).await;
        let ids = harness
            .topology
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        *identities.lock().unwrap() = ids.clone();
        harness.focus(Some(&ids[0])).await.unwrap();
        let output = harness
            .run("Finish and verify the implementation")
            .await
            .unwrap();
        assert_eq!(output.text, "Used the verified peer advice");
        assert_eq!(
            output
                .events
                .iter()
                .filter(|event| event.kind() == "peer")
                .count(),
            1
        );
        assert_eq!(
            provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|request| request.instructions.contains("Phase: peer consultation"))
                .count(),
            1
        );
    })
    .await
}

#[tokio::test]
async fn partial_provider_failures_leave_other_peers_usable_and_total_failure_is_explicit() {
    kuru_memory::test_support::closing(async {
        let failing = Arc::new(Mutex::new(String::new()));
        let selected = failing.clone();
        let provider = RecordingProvider::fallible(move |request| {
            if request.actor.ends_with(selected.lock().unwrap().as_str()) {
                anyhow::bail!("simulated provider outage");
            }
            Ok(reply("Other peers completed the task"))
        });
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider).await;
        let failed_id = harness.topology.parts[0].id.clone();
        *failing.lock().unwrap() = failed_id.clone();
        let output = harness
            .run("Keep working despite one failed peer")
            .await
            .unwrap();
        assert_eq!(output.text, "Other peers completed the task");
        assert_ne!(output.speaker, failed_id);
        assert!(
            output
                .events
                .iter()
                .any(|event| event.kind() == "error" && event.actor() == failed_id)
        );
        let all_failed = RecordingProvider::fallible(|_| anyhow::bail!("service unavailable"));
        let (_other_dir, mut unavailable) = fixture(config(Mode::Freudian), all_failed).await;
        let error = unavailable.run("Try a request").await.unwrap_err();
        assert!(error.to_string().contains("all peers failed"));
        assert_eq!(unavailable.session.turns, 0);
        let history = unavailable.history().await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].role, INTERRUPTION_ROLE);
        assert_eq!(history[1].text_projection(), INTERRUPTION_TEXT);
    })
    .await
}

#[tokio::test]
async fn dreaming_accepts_a_valid_model_proposal_and_failed_undo_remains_recoverable() {
    kuru_memory::test_support::closing(async {
        let proposer = Arc::new(Mutex::new(String::new()));
        let selected = proposer.clone();
        let provider = RecordingProvider::new(move |request| {
            if request.actor.ends_with(selected.lock().unwrap().as_str()) {
                return reply("The project would benefit from broader options").with_calls(vec![call(
                        "new-peer",
                        "dream_suggest",
                        json!({"action":"add","name":"Possibility","role":"id","instruction":"Explore practical alternatives as an equal peer"}),
                    )]);
            }
            reply("Consolidated private project knowledge")
        });
        let (_dir, mut harness) = fixture(config(Mode::Freudian), provider).await;
        *proposer.lock().unwrap() = harness.topology.parts[0].id.clone();
        let report = harness.dream().await.unwrap();
        assert_eq!(report.accepted.len(), 1);
        assert!(report.rejected.is_empty());
        let new_part = harness.resolve("Possibility").unwrap();
        harness.memory.reject_next_state_write_for_test();
        let error = harness.undo_dream().await.unwrap_err();
        assert!(format!("{error:#}").contains("injected state-save refusal before request send"));
        assert!(harness.resolve(&new_part).is_ok());
        harness.undo_dream().await.unwrap();
        assert!(harness.resolve(&new_part).is_err());
        assert!(harness.memory_for(&new_part).await.is_ok());
    })
    .await
}

#[tokio::test]
async fn speaking_peers_send_only_explicit_messages_to_configured_external_a2a_aliases() {
    kuru_memory::test_support::closing(async {
        use axum::{Json, Router, routing::post};
        let received = Arc::new(Mutex::new(Vec::<Value>::new()));
        let record = received.clone();
        let app = Router::new().route("/", post(move |Json(request): Json<Value>| {
            let record = record.clone();
            async move {
                record.lock().unwrap().push(request.clone());
                Json(json!({"jsonrpc":"2.0","id":request["id"],"result":{"message":{"parts":[{"text":"EXTERNAL-REVIEW-COMPLETE"}]}}}))
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let app = crate::permission_tests::with_card(app, &url, None);
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let provider = RecordingProvider::new(|request| {
            if request.instructions.contains("Phase: speak") {
                assert!(request.tools.iter().any(|tool| tool.name == "a2a_send"));
                if request.messages.iter().any(|message| {
                    message
                        .text_projection()
                        .contains("EXTERNAL-REVIEW-COMPLETE")
                }) {
                    return reply("Applied the external review");
                }
                return reply("Requesting a review").with_calls(vec![call(
                    "external",
                    "a2a_send",
                    json!({"agent":"reviewer","message":"Review this explicitly shared question"}),
                )]);
            }
            reply("Draft ready")
        });
        let (_dir, mut harness) = fixture(
            Config {
                external_agents: [("reviewer".into(), url)].into(),
                ..config(Mode::Freudian)
            },
            provider,
        )
        .await;
        for part in &harness.topology.parts {
            harness
                .memory
                .append(&harness.namespace(&part.id), "user", "PRIVATE-NOT-EXPORTED")
                .await
                .unwrap();
        }
        let output = harness
            .run("Ask the configured external reviewer")
            .await
            .unwrap();
        assert_eq!(output.text, "Applied the external review");
        {
            let records = received.lock().unwrap();
            assert_eq!(records.len(), 1);
            assert_eq!(records[0]["method"], "SendMessage");
            let context = records[0]["params"]["message"]["contextId"].as_str().unwrap();
            assert_eq!(context.len(), 64);
            assert!(!context.contains(&harness.session.id));
            assert!(!context.contains(&output.speaker));
            assert_eq!(
                records[0]["params"]["message"]["parts"][0]["text"],
                "Review this explicitly shared question"
            );
            assert!(!records[0].to_string().contains("PRIVATE-NOT-EXPORTED"));
            server.abort();
        }
    })
    .await
}

#[tokio::test]
async fn aborting_a_turn_cancels_provider_work_and_releases_the_pool_permit() {
    kuru_memory::test_support::closing(async {
        use std::{
            sync::atomic::{AtomicBool, AtomicUsize, Ordering},
            time::Duration,
        };
        use tokio::sync::oneshot;

        struct Guard {
            active: Arc<AtomicUsize>,
            dropped: Option<oneshot::Sender<()>>,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                self.active.fetch_sub(1, Ordering::SeqCst);
                if let Some(dropped) = self.dropped.take() {
                    let _ = dropped.send(());
                }
            }
        }
        struct Cancellable {
            stalled: AtomicBool,
            active: Arc<AtomicUsize>,
            starts: AtomicUsize,
            entered: Mutex<Option<oneshot::Sender<CompletionRequest>>>,
            dropped: Mutex<Option<oneshot::Sender<()>>>,
        }
        #[async_trait]
        impl Provider for Cancellable {
            async fn stream(
                &self,
                request: kuru_core::CompletionRequest,
                sink: &mut dyn kuru_connectors::ProviderSink,
            ) -> anyhow::Result<()> {
                sink.emit(kuru_connectors::ProviderEvent::Completed(
                    self.complete(request).await?,
                ))
                .await
            }

            async fn models(&self) -> Result<Vec<ModelInfo>> {
                Ok(vec![])
            }
            async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
                self.starts.fetch_add(1, Ordering::SeqCst);
                self.active.fetch_add(1, Ordering::SeqCst);
                let _guard = Guard {
                    active: self.active.clone(),
                    dropped: self.dropped.lock().unwrap().take(),
                };
                if let Some(entered) = self.entered.lock().unwrap().take() {
                    let _ = entered.send(request);
                }
                if self.stalled.load(Ordering::SeqCst) {
                    std::future::pending::<()>().await;
                }
                Ok(reply("Recovered after cancellation"))
            }
        }
        let (entered, request) = oneshot::channel();
        let (dropped, cancellation) = oneshot::channel();
        let provider = Arc::new(Cancellable {
            stalled: AtomicBool::new(true),
            active: Arc::new(AtomicUsize::new(0)),
            starts: AtomicUsize::new(0),
            entered: Mutex::new(Some(entered)),
            dropped: Mutex::new(Some(dropped)),
        });
    let max_parallel = 2;
        let (_dir, mut harness) = fixture(
            Config {
            max_parallel,
                ..config(Mode::Freudian)
            },
            provider.clone(),
        )
        .await;
        // Deliberately model a lost transient settlement for this exact upcoming
        // turn. The real provider abort/recovery below is unchanged; this is
        // not proof that a shell effect occurred.
        let missing_actor = harness.topology.parts[0].id.clone();
        let missing_id = harness.fixture_pending_tool_card("aborted-owned-id", &missing_actor, &call("missing-observation", "shell", json!({"command":"fixture only"}))).unwrap();
        let cards = harness.tool_card_feed();
        let initial_peers = harness
            .topology
            .parts
            .iter()
            .filter(|part| part.active)
            .count();
        assert!(initial_peers > 2, "fixture needs a queued peer");
        let started_work = harness
            .actors
            .values()
            .map(crate::actor::Actor::started_work_counter)
            .collect::<Vec<_>>();
        let permits = harness.permits.clone();
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let running = shared.clone();
        let mut task = tokio::spawn(async move {
            running
                .lock()
                .await
                .run_controlled(
                    "Start a task",
                    None,
                    "aborted-owned-id",
                    &CancellationToken::new(),
                )
                .await
        });
        // Entry follows real transcript/input commits and private-history reads.
        // Use the real-dream fixture's 30s setup bound, not the cancellation bound.
        let request = tokio::select! {
            observed = tokio::time::timeout(Duration::from_secs(30), request) => {
                match observed {
                    Ok(Ok(request)) => request,
                    error => {
                        task.abort();
                        let stopped = task.await;
                        let cleanup = shared.lock().await.shutdown(false).await;
                        panic!("provider entry after persisted setup failed: {error:?}; turn: {stopped:?}; cleanup: {cleanup:?}");
                    }
                }
            }
            ended = &mut task => {
                let cleanup = shared.lock().await.shutdown(false).await;
                panic!("turn ended before provider entry: {ended:?}; cleanup: {cleanup:?}");
            }
        };
        assert!(
            request
                .messages
                .iter()
                .any(|message| message.role == "user" && message.text_projection() == "Start a task")
        );
    // The second provider enters after its peer's own transcript and
    // private-context reads: memory statements under the budget
    // `turn_admission_deadline` follows.
    tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
            while provider.active.load(Ordering::SeqCst) != 2 {
                tokio::task::yield_now().await;
            }
    })
    .await
    .expect("two parallel providers must enter while another peer remains queued");
    // The permit waiter's Work is sent in the same round-0 `join_all`
    // (engine.rs:3879) as the two providers' Work, after only the model
    // catalog their entry already initialised (:3184) and a channel send
    // (:3277), with no memory statement of its own: the admission budget that
    // enclosed the providers' entry encloses it.
    tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
        while started_work
            .iter()
            .map(|counter| counter.load(Ordering::SeqCst))
            .sum::<u64>()
            < initial_peers as u64
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("every initial peer Work must enter its actor, including the permit waiter");
    assert_eq!(provider.starts.load(Ordering::SeqCst), 2);
    assert!(
        permits.try_acquire_many(2).is_err(),
        "parallel providers must hold both permits"
    );

    // Both parallel providers must drop; the queued third peer must never
    // begin the cancelled invocation before the next turn is admitted. This is
    // an eventual drain, not a promptness check.
    // - Each of the `max_parallel` permit holders settles its usage ledger
    //   entry (actor.rs:700) before its permit drops (actor.rs:383). On this
    //   reply-closed path the settle's result is discarded (actor.rs:776-778),
    //   so a settle that spends its whole budget does not fail this test; it
    //   only frees the permit later.
    // - The settles run one after the other on the store's write lock
    //   (kuru-memory usage_ledger.rs:381), and each starts its own
    //   `QUERY_TIMEOUT` write budget only once it holds that lock (:386).
    // - The queued peer settles nothing: the turn's cancellation, which its
    //   permit wait observes first (actor.rs:383-386, engine.rs:278-283), ends
    //   its run before it admits an invocation (actor.rs:640). So the drain is
    //   bounded by `max_parallel` write budgets, not by `initial_peers`.
    // - Not counted: after an expired write, the holder resolves its uncertain
    //   write under its own `QUERY_TIMEOUT` (kuru-memory store.rs:3885-3895)
    //   before it releases the lock. Spending that budget too would be a
    //   second stall on one path, outside the single-stall model
    //   `fixture_deadline` documents.
    let drain = kuru_memory::test_budgets::QUERY_TIMEOUT * u32::try_from(max_parallel).unwrap();
    let permit = tokio::time::timeout(drain, async {
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        cancellation
            .await
            .expect("stalled provider must be dropped");
        permits
            .acquire_many(2)
            .await
            .expect("actor pool remains open")
    })
    .await
    .expect("cancellation must drop parallel provider work and release both permits within max_parallel QUERY_TIMEOUT write budgets");
    assert_eq!(provider.active.load(Ordering::SeqCst), 0);
    drop(permit);

    provider.stalled.store(false, Ordering::SeqCst);
    // The recovery turn performs another full set of real Dolt operations.
    let output = tokio::time::timeout(Duration::from_secs(30), async {
        shared.lock().await.run("Continue").await
    })
    .await
    .expect("persisted recovery turn must complete")
    .unwrap();
    assert_eq!(output.text, "Recovered after cancellation");
    let recovered_card = cards.snapshot().0.into_iter().find(|card| card.id == missing_id).expect("missing-observation card disappeared");
    assert_eq!(recovered_card.state, crate::ToolCardState::Interrupted);
    assert!(recovered_card.output.is_none() && recovered_card.progress.is_none());
    assert_eq!(provider.active.load(Ordering::SeqCst), 0);
    assert_eq!(
        provider.starts.load(Ordering::SeqCst),
        2 + initial_peers + 1,
        "the cancelled queued peer must not reach the provider; the new turn runs normally"
    );
    assert_eq!(
        shared
            .lock()
            .await
            .session_usage()
            .await
            .unwrap()
            .invocation_count,
        (2 + initial_peers + 1) as u64,
        "only the entered cancelled invocations and the new turn are accounted"
    );
    let calls_before_retry = provider.starts.load(Ordering::SeqCst);
    let original_retry = shared
        .lock()
        .await
        .run_controlled(
            "Start a task",
            None,
            "aborted-owned-id",
            &CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert!(
        original_retry
            .to_string()
            .contains("may have reached external work")
    );
    assert_eq!(provider.starts.load(Ordering::SeqCst), calls_before_retry);
    shared.lock().await.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn one_rejected_model_does_not_discard_other_peers_dream_summaries() {
    kuru_memory::test_support::closing(async {
        let failing = Arc::new(Mutex::new(String::new()));
        let selected = failing.clone();
        let provider = RecordingProvider::fallible(move |request| {
            if request.actor.ends_with(&*selected.lock().unwrap()) {
                anyhow::bail!("one peer's model rejected the request");
            }
            Ok(reply("Retain this useful private summary"))
        });
        let (_project, mut harness) = fixture(config(Mode::Freudian), provider).await;
        let failed = harness.topology.parts[0].id.clone();
        *failing.lock().unwrap() = failed.clone();
        let report = harness.dream().await.unwrap();
        assert_eq!(report.summaries, 2);
        assert_eq!(report.rejected.len(), 1);
        assert!(report.rejected[0].contains(&failed));
        for part in &harness.topology.parts {
            let notes = harness
                .memory
                .history(&format!("{}/notes", harness.namespace(&part.id)), 10)
                .await
                .unwrap();
            if part.id == failed {
                assert!(notes.is_empty());
            } else {
                assert_eq!(
                    notes[0].text_projection(),
                    "Retain this useful private summary"
                );
            }
        }
        harness.shutdown(false).await.unwrap();
    })
    .await
}
