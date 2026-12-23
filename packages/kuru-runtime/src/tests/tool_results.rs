//! A scripted part drives real admissions, effectful tools, cursor reads and
//! provider preflight. Its only privileged view is the request it receives.

use super::*;
use crate::hook_platform_tests::{fake_hook, warm_hook_launch};

fn current(request: &CompletionRequest) -> Vec<Value> {
    request.messages[request.messages.len() - request.current_message_count.unwrap_or_default()..]
        .iter()
        .filter(|message| message.role == "tool")
        .map(|message| crate::test_receipt(message).unwrap())
        .collect()
}

fn output(receipt: &Value) -> Value {
    let text = receipt["output"].as_str().unwrap();
    assert!(serde_json::to_vec(text).unwrap().len() <= 8192 + 2);
    serde_json::from_str(text).unwrap()
}

#[tokio::test]
async fn file_pages_reconstruct_every_line_delivered_to_the_part() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let source = (1..=750)
            .map(|n| format!("row {n} 🪶 \"text\" \\path\r\n"))
            .chain(["final line without a newline".to_string()])
            .collect::<String>();
        let accumulated = Arc::new(Mutex::new(String::new()));
        let seen = accumulated.clone();
        let fixture_part = Fake::new(move |request| {
            if !request.instructions.contains("Phase: speak") {
                return answer("ready");
            }
            let offset = match current(request).first() {
                None => 1,
                Some(receipt) => {
                    let page = output(receipt);
                    let mut seen = seen.lock().unwrap();
                    let start = seen.lines().count() + 1;
                    assert_eq!(page["offset"], start);
                    let text = page["text"].as_str().unwrap();
                    assert!(!text.contains("[truncated]"));
                    seen.push_str(text);
                    assert_eq!(page["omitted_lines"], 751 - seen.lines().count());
                    if page["next_offset"].is_null() {
                        return answer("complete");
                    }
                    assert_eq!(page["next_offset"], seen.lines().count() + 1);
                    assert!(page["omitted_bytes"].as_u64().unwrap() > 0);
                    seen.lines().count() + 1
                }
            };
            answer("reading").with_calls(vec![call(
                "file_read",
                json!({
                    "path":"book.txt", "offset":offset, "limit":1000
                }),
            )])
        });
        let (dir, mut harness) = fixture(Mode::Freudian, fixture_part).await;
        std::fs::write(dir.path().join("book.txt"), &source)?;
        assert_eq!(harness.run("read book").await?.text, "complete");
        assert_eq!(*accumulated.lock().unwrap(), source);
        harness.shutdown(false).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn small_window_shares_space_across_all_large_results() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = Fake::new(|request| {
            if request.actor.ends_with("#compact") {
                return answer(&"rolling-summary.".repeat(32));
            }
            if !request.instructions.contains("Phase: speak") {
                return answer("ready");
            }
            let receipts = current(request);
            if receipts.is_empty() {
                let calls = (0..8)
                    .map(|index| ToolCall {
                        id: format!("read-{index}"),
                        name: "file_read".into(),
                        arguments: json!({"path":"book.txt","offset":index+1,"limit":1000}),
                    })
                    .collect();
                return answer("batch").with_calls(calls);
            }
            assert_eq!(receipts.len(), 8);
            for (index, receipt) in receipts.iter().enumerate() {
                let page = output(receipt);
                assert_eq!(receipt["call_id"], format!("read-{index}"));
                assert_eq!(page["offset"], index + 1);
                assert!(page["omitted_bytes"].as_u64().unwrap() > 0);
                let lines = page["text"].as_str().unwrap().lines().count();
                assert!(lines > 0);
                assert_eq!(page["next_offset"], index + lines + 1);
                assert!(serde_json::to_vec(&receipt["output"]).unwrap().len() < 4096);
            }
            answer("all eight")
        });
        let config = Config {
            mode: Mode::Freudian,
            provider: "demo".into(),
            model: "bounded-fixture".into(),
            assumed_context_window_tokens: Some(12_000),
            context_output_reserve_tokens: Some(512),
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        };
        let dir = tempfile::tempdir()?;
        std::fs::write(
            dir.path().join("book.txt"),
            "one \"escaped\" line 🪶\n".repeat(1000),
        )?;
        let mut harness = Harness::new(
            config,
            dir.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
        )
        .await?;
        assert_eq!(harness.run("many reads").await?.text, "all eight");
        let continuation = provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .find(|request| current(request).len() == 8)
            .unwrap()
            .clone();
        let measured = provider.estimate_context(&continuation).await?;
        assert_eq!(measured.budget.window.value, 12_000);
        let expected = "rolling-summary.".repeat(32);
        assert!(continuation.messages.iter().any(|message| {
            message.role == "context_summary" && message.plain_text() == Some(expected.as_str())
        }));
        measured.ensure_fits()?;
        harness.shutdown(false).await?;
        Ok(())
    })
    .await
}

#[cfg(unix)]
const SIDE_EFFECT: &str = "printf x >> effect; cat captured.txt";
#[cfg(windows)]
const SIDE_EFFECT: &str = "[IO.File]::AppendAllText('effect','x'); [Console]::Out.Write([IO.File]::ReadAllText('captured.txt'))";

#[tokio::test]
async fn only_the_live_caller_reads_the_redacted_middle_without_another_effect() -> Result<()> {
    kuru_memory::test_support::closing(async {
        const PRIVATE: &str = "retained-middle-sentinel";
        const SECRET: &str = "sk-proj-abcdefghijklmnop0123456789";
        let reference = Mutex::new(None::<String>);
        let provider = Fake::new(move |request| {
            if !request.instructions.contains("Phase: speak") { return answer("ready"); }
            assert!(request.tools.iter().any(|tool| tool.name == "tool_result_read"));
            let mut id = reference.lock().unwrap();
            if let Some(receipt) = current(request).first() {
                if receipt["is_error"] == true {
                    assert!(receipt["output"].as_str().unwrap().contains("tool result unavailable"));
                    return answer("unavailable");
                }
                let page = output(receipt);
                if page.get("text").is_some() {
                    let chunk = page["text"].as_str().unwrap();
                    assert!(chunk.contains(PRIVATE));
                    assert!(chunk.contains("api_key=[REDACTED:recognized-secret]"));
                    assert!(!chunk.contains(SECRET));
                    assert_eq!(page["offset"], 5000);
                    assert_eq!(page["next_offset"], 8000);
                    return answer("recovered");
                }
                assert_eq!(page["exit_code"], 0);
                assert_eq!(page["success"], true);
                assert!(!page.to_string().contains(PRIVATE));
                *id = Some(page["result_id"].as_str().unwrap().to_owned());
            }
            let next = match id.as_ref() {
                None => call("shell", json!({"command":SIDE_EFFECT})),
                Some(id) => call("tool_result_read", json!({"result_id":id,"offset":5000,"limit":3000})),
            };
            answer("read").with_calls(vec![next])
        });
        warm_hook_launch().await;
        let hooks = kuru_core::LifecycleHooks {
            post_tool: vec![fake_hook(
                r#"cat >> hook-input; printf '\n' >> hook-input; printf '%s' '{"decision":"observe"}'"#,
                r#"[IO.File]::AppendAllText('hook-input', [Console]::In.ReadToEnd() + [Environment]::NewLine); [Console]::Out.Write('{"decision":"observe"}')"#,
            )],
            ..Default::default()
        };
        let config = Config {
            mode: Mode::Freudian, provider: "demo".into(), model: "demo".into(),
            allow_shell: true, hooks, dream_every: 0, dream_on_exit: false,
            ..Config::default()
        };
        let project = tempfile::tempdir()?;
        std::fs::write(project.path().join("captured.txt"), format!(
            "{} {PRIVATE} api_key={SECRET} {}", "a".repeat(6500), "b".repeat(6500)
        ))?;
        let mut harness = Harness::new(config, project.path(), MemoryStore::temporary().await?, provider.clone(), None).await?;
        let owner = harness.topology.parts[0].id.clone();
        let peer = harness.topology.parts[1].id.clone();
        let session = harness.session.id.clone();
        let first = harness.run_for("one effect", Some(&owner)).await?;
        assert_eq!(first.text, "recovered");
        let hooks = std::fs::read_to_string(project.path().join("hook-input"))?;
        assert!(hooks.contains("tool_result_read"));
        assert!(!hooks.contains(PRIVATE) && !hooks.contains(SECRET));
        let stored = harness.memory_for(&owner).await?;
        let read = stored.iter().rfind(|m| m.role == "tool").unwrap();
        let metadata = output(&crate::test_receipt(read)?);
        assert_eq!(metadata["private"], true);
        assert_eq!(metadata["offset"], 5000);
        assert!(metadata.get("text").is_none());
        for data in [
            serde_json::to_string(&stored)?,
            serde_json::to_string(&harness.history().await?)?,
            serde_json::to_string(&first)?,
        ] {
            assert!(!data.contains(PRIVATE) && !data.contains(SECRET));
        }
        assert_eq!(harness.run_for("peer", Some(&peer)).await?.text, "unavailable");
        harness.new_session().await?;
        assert_eq!(harness.run_for("new session", Some(&owner)).await?.text, "unavailable");
        harness.resume_session(&session).await?;
        assert_eq!(harness.run_for("reopened", Some(&owner)).await?.text, "unavailable");
        assert_eq!(std::fs::read_to_string(project.path().join("effect"))?, "x");
        let requests = provider.requests.lock().unwrap().clone();
        assert!(requests.iter().all(|request| !serde_json::to_string(request).unwrap().contains(SECRET)));
        assert_eq!(requests.iter().filter(|request| serde_json::to_string(request).unwrap().contains(PRIVATE)).count(), 1);
        harness.shutdown(false).await?;
        Ok(())
    }).await
}

#[tokio::test]
async fn direct_peer_reply_is_part_of_the_bounded_result() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let recipient = Arc::new(Mutex::new(String::new()));
        let peer = recipient.clone();
        let provider = Fake::new(move |request| {
            if request.instructions.contains("Phase: peer consultation") {
                return answer(&format!(
                    "api_key=private-test-value {}:TAIL",
                    "z".repeat(14000)
                ));
            }
            if !request.instructions.contains("Phase: speak") {
                return answer("ready");
            }
            let receipts = current(request);
            if receipts.is_empty() {
                return answer("asking").with_calls(vec![call(
                    "peer_send",
                    json!({"to":*peer.lock().unwrap(),"message":"consult"}),
                )]);
            }
            assert_eq!(request.current_message_count, Some(1));
            let output = receipts[0]["output"].as_str().unwrap();
            assert!(output.contains("api_key=[REDACTED:recognized-secret]"));
            assert!(!output.contains("private-test-value"));
            assert!(output.contains("B omitted") && output.ends_with(":TAIL"));
            assert!(serde_json::to_vec(output).unwrap().len() <= 8192 + 2);
            answer("consulted")
        });
        let (_dir, mut harness) = fixture(Mode::Freudian, provider).await;
        let sender = harness.topology.parts[0].id.clone();
        *recipient.lock().unwrap() = harness.topology.parts[1].id.clone();
        assert_eq!(
            harness.run_for("consult", Some(&sender)).await?.text,
            "consulted"
        );
        harness.shutdown(false).await?;
        Ok(())
    })
    .await
}
