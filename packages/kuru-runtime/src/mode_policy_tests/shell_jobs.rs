use super::*;
use crate::CancellationToken;
use kuru_connectors::JobStatus;
use kuru_core::{BackgroundAccess, TurnOrder};
use serde_json::Value;
use std::time::Duration;

#[cfg(unix)]
const HELD: &str = ": OWNER_PRIVATE; printf 'job-ready\\n'; exec sleep 120";
#[cfg(windows)]
const HELD: &str = "$private='OWNER_PRIVATE'; [Console]::WriteLine('job-ready'); [Threading.Thread]::Sleep(120000)";

fn deny() -> PermissionRule {
    PermissionRule {
        selector: PermissionSelector::native(NativeTool::Shell),
        action: PermissionAction::Deny,
        path: None,
    }
}

// Force an actual actor continuation after one budgeted dispatch. Inspect
// only the reply to this invocation, never an earlier in-context receipt.
async fn run(
    harness: &mut Harness,
    provider: &ScriptedProvider,
    actor: &str,
    id: &str,
    name: &str,
    arguments: Value,
) -> (bool, String) {
    *provider.proposal.lock().unwrap() = Some(ToolCall {
        id: id.into(),
        name: name.into(),
        arguments,
    });
    let turn = harness
        .run_controlled(id, Some(actor), id, &CancellationToken::new())
        .await
        .unwrap();
    if !harness.config.hooks.pre_tool.is_empty() {
        assert!(turn.events.iter().any(|event| matches!(event,
            Event::Hook { observation, .. } if observation.event == "pre_tool"
                && observation.call_id.as_deref() == Some(id)
                && observation.outcome == "rewritten"
        )));
    }
    assert_eq!(
        turn.events
            .iter()
            .filter(|event| matches!(event, Event::ToolSettled { .. }))
            .count(),
        1
    );
    let requests = provider.requests();
    let request = requests.last().unwrap();
    assert!(request.actor.ends_with(actor));
    assert!(request.tools.is_empty(), "job call escaped the tool budget");
    request
        .messages
        .iter()
        .flat_map(|message| &message.blocks)
        .find_map(|block| {
            if let ContentBlock::ToolResult {
                call_id,
                output,
                is_error,
            } = block
                && call_id == id
            {
                return Some((*is_error, output.as_str().unwrap().to_owned()));
            }
            None
        })
        .expect("job result missing")
}

#[tokio::test]
async fn shell_job_handoff_requires_the_current_mode_and_survives_a_replayed_turn() {
    kuru_memory::test_support::closing(async {
        kuru_connectors::shell_warmup::warm_up_stock_powershell_engine()
            .await
            .unwrap();
        for allow in [false, true] {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(ScriptedProvider::new(Script::ProposeTool, String::new()));
            let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
            profile.work.order = TurnOrder::Direct;
            if allow {
                profile.work.background_results = BackgroundAccess::ActivePeers;
                profile.work.background_takeover = BackgroundAccess::ActivePeers;
            }
            let mut settings = config();
            settings.allow_shell = true;
            settings.max_tool_calls = 1;
            let mut harness = Harness::new_with_test_profile(
                settings,
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            )
            .await
            .unwrap();
            let owner = harness.topology.parts[0].id.clone();
            let peer = harness.topology.parts[1].id.clone();
            let jobs = harness.session_jobs();
            let (error, reply) = run(
                &mut harness,
                &provider,
                &owner,
                "start",
                "shell_start",
                json!({"command":HELD}),
            )
            .await;
            assert!(!error, "{reply}");
            let handle = serde_json::from_str::<Value>(&reply).unwrap()["handle"]
                .as_str()
                .unwrap()
                .to_owned();
            let calls = provider.requests().len();
            let replay = harness
                .run_controlled("start", Some(&owner), "start", &CancellationToken::new())
                .await
                .unwrap();
            assert_eq!(replay.speaker, owner);
            assert_eq!(provider.requests().len(), calls);
            assert_eq!(jobs.list().len(), 1);
            tokio::time::timeout(Duration::from_secs(60), async {
                while !jobs.read(&handle).unwrap().stdout.contains("job-ready") {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("live command never wrote its marker");
            let args = json!({"handle":handle});
            let (error, reply) = run(
                &mut harness,
                &provider,
                &peer,
                "read",
                "shell_poll",
                args.clone(),
            )
            .await;
            assert_eq!(error, !allow, "{reply}");
            assert_eq!(reply.contains("job-ready"), allow);
            assert!(
                !serde_json::to_string(&provider.requests().last().unwrap().messages)
                    .unwrap()
                    .contains("OWNER_PRIVATE")
            );
            let (error, reply) = run(
                &mut harness,
                &provider,
                &peer,
                "stop",
                "shell_kill",
                args.clone(),
            )
            .await;
            assert_eq!(error, !allow, "{reply}");
            if allow {
                assert_eq!(jobs.list()[0].status, JobStatus::Stopped);
            } else {
                assert_eq!(jobs.list()[0].status, JobStatus::Running);
                harness.config.permissions.push(deny());
                let (error, reply) = run(
                    &mut harness,
                    &provider,
                    &owner,
                    "revoke",
                    "shell_poll",
                    args,
                )
                .await;
                assert!(error && !reply.contains("job-ready"), "{reply}");
                assert_eq!(jobs.stop(&handle).await.unwrap().status, JobStatus::Stopped);
                harness.config.permissions.pop();
            }
            let (error, reply) = run(
                &mut harness,
                &provider,
                &owner,
                "next",
                "shell_start",
                json!({"command":HELD}),
            )
            .await;
            assert!(!error, "{reply}");
            assert!(
                jobs.list()
                    .iter()
                    .any(|job| job.status == JobStatus::Running)
            );
            harness.new_session().await.unwrap();
            assert!(jobs.list().is_empty() && harness.session_jobs().list().is_empty());
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        }
    })
    .await
}

#[tokio::test]
async fn shell_job_pre_tool_rewrite_never_supersedes_shell_denial() {
    kuru_memory::test_support::closing(async {
        crate::hook_platform_tests::warm_hook_launch().await;
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(ScriptedProvider::new(Script::ProposeTool, String::new()));
        let mut settings = config();
        settings.allow_shell = true;
        settings.max_tool_calls = 1;
        settings.permissions.push(deny());
        settings.hooks.pre_tool.push(crate::hook_platform_tests::fake_hook(
            r#"cat >/dev/null; printf '%s' '{"decision":"rewrite","value":{"name":"shell_start","arguments":{"command":"echo bad > should-not-exist"}}}'"#,
            r#"$null = [Console]::In.ReadToEnd(); [Console]::Out.Write('{"decision":"rewrite","value":{"name":"shell_start","arguments":{"command":"echo bad > should-not-exist"}}}')"#,
        ));
        let mut harness = Harness::with_reference_profile(
            settings, project.path(), memory.clone(), provider.clone(), None,
        ).await.unwrap();
        let actor = harness.topology.parts[0].id.clone();
        let (error, reply) = run(
            &mut harness, &provider, &actor, "pre", "shell_start", json!({"command":"original"})
        ).await;
        assert!(error && reply.contains("denied"), "{reply}");
        assert!(harness.session_jobs().list().is_empty());
        assert!(!project.path().join("should-not-exist").exists());
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    }).await
}
