use super::*;
use crate::{CancellationToken, InputOutcome, TurnInbox, TurnOutput};
use kuru_connectors::{ApprovalSender, InstructionReviewSender};
use kuru_memory::{PublicTranscriptEntry, TurnBoundary};
use std::time::Duration;
use tokio::sync::mpsc;

async fn submit(harness: &mut Harness, inbox: &TurnInbox) -> Result<TurnOutput> {
    let run = harness
        .run_interactive(
            "initial request",
            inbox,
            &CancellationToken::new(),
            ApprovalSender::new(mpsc::channel(1).0),
            InstructionReviewSender::new(mpsc::channel(1).0),
        )
        .await?;
    assert!(!run.reused);
    Ok(run.output)
}

#[tokio::test]
async fn added_input_follows_the_flow_without_expanding_its_budget() {
    kuru_memory::test_support::closing(async {
        let mut baseline = None;
        for change in [
            None,
            Some(FlowChange::AddFirst),
            Some(FlowChange::AddLast),
            Some(FlowChange::AddNobody),
            Some(FlowChange::AddUnscheduled),
        ] {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
            if let Some(change) = change {
                profile.flow = Arc::new(AlternateFlow { base: profile.flow.clone(), change });
            }
            let provider = Arc::new(ScriptedProvider::new(Script::Plain, String::new()));
            let mut harness = Harness::new_with_test_profile(
                config(), project.path(), memory.clone(), provider.clone(), None, profile,
            ).await.unwrap();
            let inbox = TurnInbox::new(&harness.session.id, "policy");
            let ticket = change.map(|_| inbox.offer("correction").unwrap());
            let result = submit(&mut harness, &inbox).await;
            let requests = provider.requests();
            if matches!(change, Some(FlowChange::AddUnscheduled)) {
                assert!(result.is_err());
                assert!(requests.is_empty());
                assert!(inbox.withdraw(ticket.unwrap()));
            } else {
                let result = result.unwrap();
                let budget = (requests.len(), result.input_tokens, result.output_tokens, result.limited);
                assert_eq!(*baseline.get_or_insert(budget), budget);
                let peers: BTreeSet<_> = requests.iter()
                    .filter(|request| request.instructions.contains("Phase: deliberate"))
                    .map(|request| request.actor.clone()).collect();
                assert!(peers.len() > 1);
                let expected = match change {
                    Some(FlowChange::AddFirst) => peers.first(),
                    Some(FlowChange::AddLast) => peers.last(),
                    _ => None,
                };
                let recipients: Vec<_> = requests.iter()
                    .filter(|request| request.instructions.contains("Phase: deliberate"))
                    .filter(|request| request.messages.iter().any(|message| message.plain_text() == Some("correction")))
                    .map(|request| &request.actor).collect();
                assert_eq!(recipients, expected.into_iter().collect::<Vec<_>>());
                if expected.is_some() {
                    assert!(matches!(inbox.take_outcomes().as_slice(), [InputOutcome::Added(id)] if Some(*id) == ticket));
                    assert!(!inbox.withdraw(ticket.unwrap()));
                } else if let Some(ticket) = ticket {
                    assert!(inbox.withdraw(ticket));
                }
                assert!(submit(&mut harness, &inbox).await.is_err());
            }
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        }
    }).await
}

pub(super) fn held_tool() -> ToolCall {
    #[cfg(unix)]
    let command = "if test -f started; then touch repeated; fi; touch started; i=0; while ! test -f release && test $i -lt 400; do sleep 0.05; i=$((i+1)); done; test -f release";
    #[cfg(windows)]
    let command = "if (Test-Path started) { New-Item repeated } ; New-Item started ; for ($i=0; $i -lt 400 -and !(Test-Path release); $i++) { Start-Sleep -Milliseconds 50 } ; if (!(Test-Path release)) { exit 1 }";
    ToolCall {
        id: "held-tool".into(),
        name: "shell".into(),
        arguments: json!({ "command": command }),
    }
}

#[tokio::test]
async fn added_input_joins_after_a_real_tool_and_keeps_hooks_retry_and_fork_order() {
    kuru_memory::test_support::closing(async {
        crate::hook_platform_tests::warm_hook_launch().await;
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(ScriptedProvider::new(Script::SpeakingHeldShell, String::new()));
        let mut settings = config();
        settings.max_tool_calls = 1;
        settings.permissions.push(PermissionRule {
            action: PermissionAction::Allow,
            selector: PermissionSelector::native(NativeTool::Shell),
            path: None,
        });
        settings.hooks.pre_turn.push(crate::hook_platform_tests::fake_hook(
            r#"input=$(cat); case "$input" in
                *"refused message"*) printf '%s' '{"decision":"deny","reason":"refused by local policy"}' ;;
                *"original correction"*) printf '%s' '{"decision":"rewrite","value":{"input":"effective correction"}}' ;;
                *) printf '%s' '{"decision":"allow"}' ;; esac"#,
            r#"$i = [Console]::In.ReadToEnd()
            if ($i.Contains('refused message')) { [Console]::Out.Write('{"decision":"deny","reason":"refused by local policy"}') }
            elseif ($i.Contains('original correction')) { [Console]::Out.Write('{"decision":"rewrite","value":{"input":"effective correction"}}') }
            else { [Console]::Out.Write('{"decision":"allow"}') }"#,
        ));
        let mut harness = Harness::new(settings, project.path(), memory.clone(), provider.clone(), None).await.unwrap();
        let source = harness.session.id.clone();
        let inbox = TurnInbox::new(&source, "held");
        let (output, tickets) = tokio::join!(submit(&mut harness, &inbox), async {
            tokio::time::timeout(Duration::from_secs(25), async {
                while !project.path().join("started").exists() {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }).await.expect("shell did not reach its hold");
            let refused = inbox.offer("refused message").unwrap();
            let joined = inbox.offer("original correction").unwrap();
            let literal = inbox.offer("additional context").unwrap();
            let removed = inbox.offer("discard this").unwrap();
            assert!(inbox.withdraw(removed));
            std::fs::write(project.path().join("release"), b"release").unwrap();
            (refused, joined, literal)
        });
        let output = output.unwrap();
        assert!(matches!(
            inbox.take_outcomes().as_slice(),
            [InputOutcome::Denied(id, reason), InputOutcome::Added(joined), InputOutcome::Added(literal)]
                if (*id, *joined, *literal) == tickets && reason.contains("refused by local policy")
        ));
        let requests = provider.requests();
        let speaking = requests.iter().filter(|request| request.instructions.contains("Phase: speak and act")).collect::<Vec<_>>();
        assert_eq!(speaking.len(), 2);
        let rendered = |request: &CompletionRequest| serde_json::to_string(request).unwrap();
        for request in &requests {
            let text = rendered(request);
            assert!(!text.contains("refused message") && !text.contains("discard this"));
            assert!(!text.contains("original correction") && !text.contains("kuru-hook"));
        }
        assert!(!rendered(speaking[0]).contains("effective correction"));
        let after = rendered(speaking[1]);
        assert!(after.contains("effective correction") && after.contains("additional context"));
        assert!(after.contains("held-tool"));
        assert!(!project.path().join("repeated").exists());
        assert_eq!(output.events.iter().filter(|event| matches!(event, Event::ToolSettled { .. })).count(), 1);
        let settled = output.events.iter().position(|event| matches!(event, Event::ToolSettled { observation, .. } if observation.outcome == ToolOutcome::Ok)).unwrap();
        let retry = harness.retry_last(&CancellationToken::new()).await.unwrap();
        assert!(retry.reused);
        assert_eq!(provider.requests().len(), requests.len());
        for events in [&output.events, &retry.output.events] {
            let added = events.iter().position(|event| event.kind() == "input-added").unwrap();
            assert!(added > settled && added + 2 < events.len());
            assert_eq!(events[added].detail(), "original correction");
            assert_eq!(events[added + 1].detail(), "additional context");
        }
        let page = memory.public_transcript_page(&source, None, 16).await.unwrap();
        let [PublicTranscriptEntry::Turn { record }] = page.records.as_slice() else { panic!("one turn expected") };
        assert_eq!(record.additions().len(), 2);
        assert!(record.additions()[0].rewritten);
        assert_eq!(record.additions()[0].text, "original correction");
        assert_eq!(record.additions()[0].before, TurnBoundary::Speaking(2));
        let fork = harness.fork_session(&source, &record.node_id, "fork").await.unwrap();
        assert_eq!(memory.public_transcript_page(&fork, None, 16).await.unwrap().records, page.records);
        harness.run("fork follow up").await.unwrap();
        for request in &provider.requests()[requests.len()..] {
            let text = rendered(request);
            assert!(text.contains("effective correction") && text.contains("additional context"));
            assert!(!text.contains("original correction") && !text.contains("refused message"));
        }
        harness.resume_session(&source).await.unwrap();
        assert_eq!(memory.public_transcript_page(&source, None, 16).await.unwrap().records, page.records);
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    }).await
}
