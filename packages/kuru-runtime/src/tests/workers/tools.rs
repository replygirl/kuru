use super::*;
use crate::hook_platform_tests::{fake_hook, warm_hook_launch};
use kuru_core::{HookCommand, ToolHookMatcher};

fn matched(name: &str, mut command: HookCommand) -> HookCommand {
    command.matcher = Some(ToolHookMatcher {
        tool: name.into(),
        alias: None,
    });
    command
}

pub(super) async fn worker_host(
    project: &Path,
    private: &Path,
    memory: &MemoryStore,
    provider: Arc<dyn Provider>,
    config: Config,
    nested: bool,
) -> Result<Harness> {
    let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
    profile.work.order = TurnOrder::Direct;
    profile.work.handoffs = Handoffs::Workers;
    let mut tools = super::super::work::writing_host(project, private, &config)?;
    if nested {
        tools = tools.with_instruction_gate(crate::permission_tests::first_path_instructions());
    }
    Harness::with_test_profile_and_tools(
        config,
        &project.canonicalize()?,
        memory.clone(),
        provider,
        None,
        profile,
        tools,
    )
    .await
}

fn matching_hooks(config: &mut Config) {
    config.hooks.pre_tool.push(matched("file_write",fake_hook(
        r#"cat >/dev/null; printf '%s' '{"decision":"rewrite","value":{"name":"file_write","arguments":{"path":"blocked.txt","content":"rewrite once"}}}'"#,
        r#"$null = [Console]::In.ReadToEnd(); [Console]::Out.Write('{"decision":"rewrite","value":{"name":"file_write","arguments":{"path":"blocked.txt","content":"rewrite once"}}}')"#,
    )));
    config.hooks.post_tool.push(matched("file_read",fake_hook(
        r#"cat >/dev/null; printf '%s' '{"decision":"annotate","annotation":"WORKER_HOOK_ONLY"}'"#,
        r#"$null = [Console]::In.ReadToEnd(); [Console]::Out.Write('{"decision":"annotate","annotation":"WORKER_HOOK_ONLY"}')"#,
    )));
}

#[tokio::test]
async fn a_worker_calls_only_granted_tools_and_its_tool_exchanges_stay_private() -> Result<()> {
    kuru_memory::test_support::closing(async {
        warm_hook_launch().await;
        let project = tempfile::tempdir()?;
        std::fs::write(
            project.path().join("source.txt"),
            "WORKER_FILE_ONLY sk-proj-abcdefghijklmnop",
        )?;
        let private = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut config = settings(4, PermissionAction::Allow);
        config.allow_write = true;
        config.permissions.push(PermissionRule {
            action: PermissionAction::Deny,
            selector: PermissionSelector::native(NativeTool::FileWrite),
            path: Some("blocked.txt".into()),
        });
        matching_hooks(&mut config);
        let proposed = AtomicBool::new(false);
        let provider = Fake::new(move |r| {
            if !is_worker(r) {
                if !proposed.swap(true, Ordering::SeqCst) {
                    return answer("handoff").with_calls(vec![delegate("check the example")]);
                }
                return answer("public");
            }
            if r.messages.len() == 1 {
                let mut read = call("file_read", json!({"path":"source.txt"}));
                read.id = "WORKER_CALL_ID_ONLY".to_owned();
                return answer("WORKER_PLAN_ONLY").with_calls(vec![
                    read,
                    call(
                        "file_write",
                        json!({"path":"candidate.txt","content":"original"}),
                    ),
                    call("ask_user", json!({"question":"NOT_ALLOWED"})),
                ]);
            }
            answer("workspace checked")
        });
        let mut h = worker_host(
            project.path(),
            private.path(),
            &memory,
            provider.clone(),
            config,
            false,
        )
        .await?;
        let output = tokio::time::timeout(TURN_BUDGET, h.run("go")).await??;
        assert_eq!(output.text, "public");
        assert!(!output.limited);
        let held = records(&h).await?;
        let [info] = held.as_slice() else {
            panic!("unexpected worker count")
        };
        assert_eq!(info.outcome, Some(WorkerOutcome::Returned));
        let read = memory
            .workers(&h.scope, &h.session.id)?
            .read(&info.id)
            .await?;
        assert_eq!(read.messages.len(), 5);
        let body = serde_json::to_string(&read.messages)?;
        assert!(body.contains("WORKER_FILE_ONLY") && body.contains("WORKER_PLAN_ONLY"));
        assert!(body.contains("WORKER_CALL_ID_ONLY"));
        assert!(!body.contains("sk-proj-abc"));
        assert!(body.contains("tool is not offered"), "{body}");
        assert!(output.events.iter().any(|event| matches!(
            event,
            Event::Interaction {
                notice: InteractionNotice::Worker {
                    state: WorkerState::Denied,
                    ..
                },
                ..
            }
        )));
        let observed = output.events.iter().any(
            |event| matches!(event, Event::Hook {observation,..} if observation.event=="post_tool"),
        );
        assert!(observed);
        assert!(!project.path().join("candidate.txt").exists());
        assert!(!project.path().join("blocked.txt").exists());
        let history = memory.history(&h.namespace(&info.origin.part), 32).await?;
        let parent = serde_json::to_string(&history)?;
        assert!(parent.contains("workspace checked"));
        let public = serde_json::to_string(&output)?;
        for private in [
            "WORKER_FILE_ONLY",
            "WORKER_PLAN_ONLY",
            "WORKER_HOOK_ONLY",
            "WORKER_CALL_ID_ONLY",
            "candidate.txt",
            "NOT_ALLOWED",
        ] {
            assert!(
                !public.contains(private) && !parent.contains(private),
                "{private}"
            );
        }
        {
            let sent = provider.requests.lock().unwrap();
            let workers = sent.iter().filter(|r| is_worker(r)).collect::<Vec<_>>();
            assert_eq!(workers.len(), 2);
            let offered = &workers[0].tools;
            assert!(offered.iter().any(|tool| tool.name == "file_read"));
            assert!(offered.iter().any(|tool| tool.name == "delegate"));
            for hidden in [
                "ask_user",
                "peer_send",
                "remember",
                "memory_search",
                "image_read",
                "web_search",
            ] {
                assert!(!offered.iter().any(|tool| tool.name == hidden), "{hidden}");
            }
            assert!(workers[1].tools.is_empty());
            assert_eq!(workers[1].current_message_count, Some(3));
            assert!(serde_json::to_string(&workers[1].messages)?.contains("WORKER_FILE_ONLY"));
            for parent in sent.iter().filter(|r| !is_worker(r)) {
                assert!(!serde_json::to_string(&parent.messages)?.contains("WORKER_FILE_ONLY"));
            }
        }
        let counts = memory.usage_ledger()?.breakdown(&h.session.id).await?;
        assert_eq!(counts.actors[&info.origin.part].provider_attempts, 4);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_worker_path_review_invalidates_all_stale_writes_across_the_handoff() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        std::fs::create_dir(project.path().join("src"))?;
        let memory = MemoryStore::temporary().await?;
        let mut config = settings(8, PermissionAction::Allow);
        config.max_parallel = 2;
        config.allow_write = true;
        let provider = Fake::new(|req| {
            let write = |name: &str| {
                call(
                    "file_write",
                    json!({"path":format!("src/{name}"),"content":"text"}),
                )
            };
            let fresh = req.instructions.contains("new path-qualified instruction");
            if !is_worker(req) {
                if fresh {
                    return answer("replanned");
                }
                return answer("parent").with_calls(vec![
                    delegate("update the file"),
                    delegate("sibling"),
                    write("stale-parent"),
                ]);
            }
            if req.messages[0].plain_text() == Some("sibling") {
                // This request was prepared with the old instructions,
                // even though the first worker settles before it can act.
                if req.messages.len() == 1 {
                    assert!(!fresh);
                    return answer("sibling plan").with_calls(vec![write("stale-sibling")]);
                }
                assert!(fresh);
                return answer("replanned sibling");
            }
            if !fresh {
                return answer("propose")
                    .with_calls(vec![write("stale-first"), write("stale-next")]);
            }
            if req.current_message_count == Some(2) {
                return answer("retry").with_calls(vec![write("fresh")]);
            }
            answer("updated")
        });
        let mut h = worker_host(
            project.path(),
            private.path(),
            &memory,
            provider,
            config,
            true,
        )
        .await?;
        let output = tokio::time::timeout(TURN_BUDGET, h.run("go")).await??;
        assert_eq!(output.text, "replanned");
        assert_eq!(records(&h).await?.len(), 2);
        assert_eq!(
            std::fs::read_to_string(project.path().join("src/fresh"))?,
            "text"
        );
        assert_eq!(std::fs::read_dir(project.path().join("src"))?.count(), 1);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn worker_tools_stop_at_the_shared_turn_cap_and_private_size_limit() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for (path, limit, expected) in [
            ("turn", 2, TurnLimitReason::ToolCalls),
            ("size", 100, TurnLimitReason::WorkerTranscript),
            ("last", 3, TurnLimitReason::WorkerRequests),
        ] {
            let mut config = settings(limit, PermissionAction::Allow);
            config.allow_write = true;
            let proposed = AtomicBool::new(false);
            let steps = AtomicUsize::default();
            let provider = Fake::new(move |r| {
                if !is_worker(r) {
                    if proposed.swap(true, Ordering::SeqCst) {
                        return answer("settled");
                    }
                    return answer("parent").with_calls(vec![delegate("bound")]);
                }
                if path == "last" {
                    if steps.fetch_add(1, Ordering::SeqCst) < 7 {
                        return answer("");
                    }
                    assert!(r.tools.is_empty());
                }
                let mut calls = vec![
                    call("file_write", json!({"path":path,"content":"first"})),
                    call("file_write", json!({"path":"second","content":"second"})),
                ];
                if path == "size" {
                    // The proposal itself fits. Reserving even minimum-size
                    // receipts for every ID does not, so no effect may run.
                    for _ in 0..700 {
                        calls.push(call("file_read", json!({"path":"x".repeat(1200)})));
                    }
                }
                answer("work").with_calls(calls)
            });
            let mut h = worker_host(
                project.path(),
                private.path(),
                &memory,
                provider,
                config,
                false,
            )
            .await?;
            let output = tokio::time::timeout(TURN_BUDGET, h.run("go")).await??;
            assert_eq!(output.limit_reasons, Some(vec![expected]));
            assert_eq!(records(&h).await?[0].outcome, Some(WorkerOutcome::Limited));
            assert_eq!(project.path().join(path).exists(), path == "turn");
            assert!(!project.path().join("second").exists());
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

fn record_hook() -> HookCommand {
    fake_hook(
        r#"cat >/dev/null; printf x >> seen; printf '%s' '{"decision":"allow"}'"#,
        r#"$null = [Console]::In.ReadToEnd(); [IO.File]::AppendAllText('seen','x'); [Console]::Out.Write('{"decision":"allow"}')"#,
    )
}

#[tokio::test]
async fn a_delegation_and_its_worker_share_one_hook_budget() -> Result<()> {
    kuru_memory::test_support::closing(async {
        warm_hook_launch().await;
        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut config = settings(2, PermissionAction::Allow);
        config.allow_write = true;
        config.hooks.max_invocations = 1;
        config.hooks.pre_tool.push(record_hook());
        let proposed = AtomicBool::default();
        let provider = Fake::new(move |r| {
            if !is_worker(r) {
                if proposed.swap(true, Ordering::SeqCst) {
                    return answer("done");
                }
                return answer("parent").with_calls(vec![delegate("check")]);
            }
            if r.messages.len() == 1 {
                return answer("worker").with_calls(vec![call(
                    "file_write",
                    json!({"path":"unexpected","content":"x"}),
                )]);
            }
            assert!(
                serde_json::to_string(&r.messages)
                    .unwrap()
                    .contains("pre-tool hook failed")
            );
            answer("blocked")
        });
        let mut h = worker_host(
            project.path(),
            private.path(),
            &memory,
            provider,
            config,
            false,
        )
        .await?;
        let result = tokio::time::timeout(TURN_BUDGET, h.run("go")).await??;
        assert_eq!(result.text, "done");
        assert_eq!(records(&h).await?[0].outcome, Some(WorkerOutcome::Returned));
        assert_eq!(std::fs::read_to_string(project.path().join("seen"))?, "x");
        assert!(!project.path().join("unexpected").exists());
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[test]
#[ignore = "invoked as a descendant of the worker's shell"]
fn worker_process() -> Result<()> {
    kuru_connectors::shell_job_fixture::child()
}

#[tokio::test]
async fn a_nested_shell_timeout_reaches_its_worker_and_both_workers_return() -> Result<()> {
    kuru_memory::test_support::closing(async {
        kuru_connectors::shell_warmup::warm_up_stock_powershell_engine().await?;
        let root = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let called = AtomicBool::new(false);
        let provider = Fake::new(move |r| {
            if !is_worker(r) {
                return if called.swap(true, Ordering::SeqCst) {
                    answer("finished")
                } else {
                    answer("delegate").with_calls(vec![delegate("outer")])
                };
            }
            let outer = r.messages[0].plain_text() == Some("outer");
            if r.messages.len() == 1 {
                if outer {
                    return answer("delegate").with_calls(vec![delegate("inner")]);
                }
                let command = if cfg!(windows) {
                    "Start-Sleep -Seconds 10"
                } else {
                    "sleep 10"
                };
                return answer("try").with_calls(vec![call(
                    "shell",
                    json!({"command":command, "timeout_ms":100}),
                )]);
            }
            let receipt = crate::test_receipt(r.messages.last().unwrap()).unwrap();
            let output = receipt["output"].as_str().unwrap();
            if outer {
                assert!(output.contains("replanned"), "{receipt}");
                assert!(!output.contains("timed out"));
                answer("outer done")
            } else {
                assert!(output.contains("timed out"), "{receipt}");
                answer("replanned")
            }
        });
        let mut config = settings(6, PermissionAction::Allow);
        config.allow_shell = true;
        let mut h = worker_host(
            root.path(),
            private.path(),
            &memory,
            provider,
            config,
            false,
        )
        .await?;
        let output = tokio::time::timeout(TURN_BUDGET, h.run("go")).await??;
        assert_eq!(output.text, "finished");
        let rows = records(&h).await?;
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|row| row.outcome == Some(WorkerOutcome::Returned))
        );
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

struct WorkerShell {
    proposed: AtomicBool,
    command: String,
    tool: &'static str,
    siblings: bool,
    ready: tokio::sync::Notify,
    released: AtomicUsize,
}

#[async_trait]
impl Provider for WorkerShell {
    async fn release_worker(&self, _: &str) {
        self.released.fetch_add(1, Ordering::SeqCst);
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(&self, r: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let completion = if !is_worker(&r) {
            if self.proposed.swap(true, Ordering::SeqCst) {
                answer("done")
            } else if self.siblings {
                let mut outer = delegate("tree");
                outer.id = "handoff-tree".into();
                answer("parent").with_calls(vec![outer, delegate("wait")])
            } else {
                let mut request = delegate("inspect");
                request.id = format!("handoff-{}", self.tool);
                answer("parent").with_calls(vec![request])
            }
        } else if r.messages[0].plain_text() == Some("wait") {
            sink.emit(ProviderEvent::Usage(kuru_core::Usage {
                input_tokens: Some(13),
                ..Default::default()
            }))
            .await?;
            self.ready.notify_one();
            return std::future::pending().await;
        } else if r.messages[0].plain_text() == Some("tree") {
            assert_eq!(r.messages.len(), 1, "cancelled worker made another request");
            answer("handoff").with_calls(vec![delegate("inspect")])
        } else if r.messages.len() == 1 {
            assert!(r.tools.iter().any(|spec| spec.name == self.tool));
            answer("child").with_calls(vec![call(self.tool, json!({"command":self.command}))])
        } else {
            assert_eq!(self.tool, "shell_start");
            let started = crate::test_receipt(r.messages.last().unwrap())?;
            assert!(
                started["output"]
                    .as_str()
                    .is_some_and(|s| s.contains("handle")),
                "{started}"
            );
            self.ready.notified().await;
            answer("child complete")
        };
        sink.emit(ProviderEvent::Completed(completion)).await
    }
}

async fn exercise_process(
    memory: &MemoryStore,
    project: &Path,
    private: &Path,
    tool: &'static str,
    siblings: bool,
) -> Result<()> {
    use tokio::time::timeout;
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let command = kuru_connectors::shell_job_fixture::command(
        listener.local_addr()?.port(),
        "tests::workers::tools::worker_process",
    )?;
    let provider = Arc::new(WorkerShell {
        tool,
        siblings,
        command,
        proposed: AtomicBool::default(),
        ready: tokio::sync::Notify::new(),
        released: AtomicUsize::default(),
    });
    let mut config = settings(if siblings { 4 } else { 2 }, PermissionAction::Allow);
    if siblings {
        config.max_parallel = 2;
    }
    config.allow_shell = true;
    let mut h = worker_host(project, private, memory, provider.clone(), config, false).await?;
    let cancel = CancellationToken::new();
    let mut work = Box::pin(h.run_cancellable("go", None, &cancel));
    let mut child = tokio::select! {
        ready = timeout(TURN_BUDGET, listener.accept()) => ready??.0,
        result = &mut work => {
            anyhow::bail!("worker {tool} ended before descendant connected: {result:?}")
        }
    };
    let mut marker = [0];
    timeout(TURN_BUDGET, child.read_exact(&mut marker)).await??;
    assert_eq!(marker, *b"r");
    if tool == "shell_start" {
        provider.ready.notify_one();
    } else {
        if siblings {
            tokio::select! {
                ready = timeout(TURN_BUDGET, provider.ready.notified()) => ready?,
                result = &mut work => anyhow::bail!("second sibling did not overlap: {result:?}"),
            }
        }
        cancel.cancel();
    }
    let result = timeout(TURN_BUDGET, work).await?;
    let rows = records(&h).await?;
    let info = &rows[0];
    assert_eq!(provider.released.load(Ordering::SeqCst), rows.len());
    if tool == "shell_start" {
        assert_eq!(result?.text, "done");
        assert_eq!(info.outcome, Some(WorkerOutcome::Returned));
    } else {
        assert!(crate::engine::turn_was_cancelled(&result.unwrap_err()));
        assert!(info.outcome.is_none());
        if siblings {
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[1].outcome, Some(WorkerOutcome::Cancelled));
            assert_eq!(rows[2].origin.parent.as_ref(), Some(&info.id));
            assert!(rows[2].outcome.is_none());
            let usage = memory.usage_ledger()?.breakdown(&h.session.id).await?;
            assert_eq!(usage.session.invocation_count, 4);
            assert_eq!(usage.actors[&info.origin.part].provider_attempts, 4);
            assert_eq!(usage.session.known_usage.input_tokens, Some(34));
            assert_eq!(h.permits.available_permits(), 2);
        }
        let expected = if siblings {
            "handoff-tree"
        } else {
            "handoff-shell"
        };
        let history = memory.history(&h.namespace(&info.origin.part), 32).await?;
        let mut receipts = history.iter().filter(|m| {
            matches!(m.blocks.as_slice(), [ContentBlock::ToolResult { call_id, .. }] if call_id == expected)
        });
        let settled = crate::test_receipt(receipts.next().expect("missing worker receipt"))?;
        assert!(receipts.next().is_none());
        let text = settled["output"].as_str().unwrap();
        assert!(text.contains("outcome unknown"), "{settled}");
        assert!(!text.contains("KURU_SHELL_CHILD_PORT"));
    }
    match timeout(TURN_BUDGET, child.read(&mut marker)).await? {
        Ok(0) => {}
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::ConnectionReset
            ) => {}
        other => anyhow::bail!("worker {tool} left a live descendant: {other:?}"),
    }
    h.shutdown(false).await?;
    Ok(())
}

#[tokio::test]
async fn completion_and_cancellation_drain_the_owned_worker_shell_tree() -> Result<()> {
    kuru_memory::test_support::closing(async {
        kuru_connectors::shell_warmup::warm_up_stock_powershell_engine().await?;
        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for (tool, siblings) in [("shell_start", false), ("shell", false), ("shell", true)] {
            exercise_process(&memory, project.path(), private.path(), tool, siblings).await?;
        }
        memory.close().await
    })
    .await
}
