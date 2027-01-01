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
                    assert!(matches!(inbox.take_outcomes().unwrap().as_slice(), [InputOutcome::Added(id)] if Some(*id) == ticket));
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
async fn an_early_correction_or_an_answer_retires_the_original_permission_intent() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{
            ApprovalAnswer, ToolReviews,
            permissions::review::{Reason, ReviewSession, ReviewSource, Unavailable},
            questions::Answer,
        };

        for ask in [false, true] {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let script = if ask {
                Script::SpeakingQuestion
            } else {
                Script::ProposeTool
            };
            let provider = Arc::new(ScriptedProvider::new(script, String::new()));
            *provider.proposal.lock().unwrap() = Some(ToolCall {
                id: "stale".into(),
                name: "file_write".into(),
                arguments: json!({"path":"guide.md","content":"approved"}),
            });
            let mut harness =
                Harness::new(config(), project.path(), memory.clone(), provider, None).await?;
            let inbox = TurnInbox::new(&harness.session.id, "corrected");
            let correction = "Only inspect. Do not write.";
            if !ask {
                inbox.offer(correction).expect("early input");
            }

            let intent = "Write approved to guide.md.";
            let review = ReviewSession::new(Default::default())?;
            let (sender, mut requests) = mpsc::channel(1);
            let approval = ApprovalSender::new(sender).with_review(
                review.clone(),
                Arc::new(Unavailable(ReviewSource::Provider)),
                intent,
            );
            let (questions, mut replies) = mpsc::channel(1);
            let stop = CancellationToken::new();
            let turn = harness.run_interactive_with_reviews(
                intent,
                None,
                &inbox,
                &stop,
                ToolReviews {
                    permission: Some(&approval),
                    questions: Some(&questions),
                    ..Default::default()
                },
            );
            let respond = async {
                if ask {
                    let question = replies.recv().await.expect("request for public input");
                    assert!(
                        question
                            .reply
                            .send(Answer::Accept(vec![correction.into()]))
                            .is_ok()
                    );
                }
                let request = requests.recv().await.expect("manual write decision");
                assert!(request.display.label.contains(Reason::InputChanged.label()));
                request.reply.send(ApprovalAnswer::Deny).unwrap();
            };
            tokio::time::timeout(crate::tests::TURN_BUDGET, async {
                tokio::pin!(turn);
                tokio::select! {
                    result = &mut turn => {
                        result?;
                        anyhow::bail!("turn finished without asking about the corrected write")
                    }
                    () = respond => turn.await,
                }
            })
            .await
            .expect("corrected turn did not settle")?;
            assert!(!project.path().join("guide.md").exists());
            let observations = review.recent();
            assert_eq!(observations.len(), 1);
            assert_eq!(observations[0].passes, 0);
            harness.shutdown(false).await?;
            memory.close().await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn public_question_and_waiting_draft_keep_separate_origins_on_retry_and_fork() {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{ToolReviews, questions::{Answer, Input}};
        crate::hook_platform_tests::warm_hook_launch().await;
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(ScriptedProvider::new(Script::SpeakingQuestion, String::new()));
        let mut settings = config();
        settings.max_tool_calls = 1;
        settings.permissions.push(PermissionRule {
            action: PermissionAction::Ask,
            selector: PermissionSelector::native(NativeTool::AskUser),
            path: None,
        });
        settings.hooks.pre_tool.push(crate::hook_platform_tests::fake_hook(
            r#"cat >/dev/null; printf '%s' '{"decision":"rewrite","value":{"name":"ask_user","arguments":{"question":"Which branch?"}}}'"#,
            r#"$null = [Console]::In.ReadToEnd(); [Console]::Out.Write('{"decision":"rewrite","value":{"name":"ask_user","arguments":{"question":"Which branch?"}}}')"#,
        ));
        settings.hooks.pre_turn.push(crate::hook_platform_tests::fake_hook(
            r#"case "$(cat)" in *"and include tests"*) printf '%s' '{"decision":"rewrite","value":{"input":"effective companion"}}' ;; *) printf '%s' '{"decision":"allow"}' ;; esac"#,
            r#"if ([Console]::In.ReadToEnd().Contains('and include tests')) { [Console]::Out.Write('{"decision":"rewrite","value":{"input":"effective companion"}}') } else { [Console]::Out.Write('{"decision":"allow"}') }"#,
        ));
        let mut harness = Harness::new(settings, project.path(), memory.clone(), provider.clone(), None).await.unwrap();
        let source = harness.session.id.clone();
        let inbox = TurnInbox::new(&source, "asking");
        let (questions, mut receive) = mpsc::channel(1);
        let cancel = CancellationToken::new();
        let mut requester = String::new();
        let (result, ticket) = tokio::join!(
            harness.run_interactive_with_reviews("first", None, &inbox, &cancel, ToolReviews {
                questions: Some(&questions), ..Default::default()
            }),
            async {
                let request = tokio::time::timeout(Duration::from_secs(60), receive.recv()).await.expect("foreground question missing").unwrap();
                assert!(matches!(request.question.input, Input::PublicAnswer));
                assert_eq!(request.question.message, "Which branch?");
                requester = request.question.requester.clone();
                let ticket = inbox.offer("and include tests").unwrap();
                assert!(request.reply.send(Answer::Accept(vec!["my answer".into()])).is_ok());
                ticket
            }
        );
        let result = result.unwrap();
        assert!(matches!(inbox.take_outcomes().unwrap().as_slice(), [InputOutcome::Added(id)] if *id == ticket));
        assert_eq!(result.output.events.iter().filter(|e| matches!(e, Event::ToolStarted{name,..} if name == "ask_user")).count(),1);
        assert_eq!(result.output.events.iter().filter(|e| matches!(e, Event::ToolSettled{..})).count(),1);
        let requests = provider.requests();
        let active = requests.last().unwrap();
        assert!(active.tools.is_empty(), "question did not consume its one tool slot");
        assert!(active.messages.iter().flat_map(|m| &m.blocks).any(|block| {
            matches!(block, ContentBlock::ToolResult {call_id, output, is_error:false} if call_id=="question" && output.to_string().contains("my answer"))
        }));
        let page = memory.public_transcript_page(&source,None,10).await.unwrap();
        let [PublicTranscriptEntry::Turn {record}] = page.records.as_slice() else {panic!("expected one turn")};
        let [response, draft] = record.additions() else {panic!("expected the answer and the correction")};
        let question = response.question.as_ref().unwrap();
        assert_eq!(question.prompt,"Which branch?");
        assert!(active.actor.ends_with(&question.actor));
        let part = harness.topology.parts.iter().find(|p|p.id==question.actor).unwrap();
        assert_eq!(question.name,part.name);
        assert_eq!(requester,format!("Part · {}",part.name));
        assert_eq!(response.before,TurnBoundary::Speaking(2));
        assert_eq!(response.text,"my answer");
        assert!(draft.question.is_none() && draft.rewritten);
        assert_eq!(draft.text,"and include tests");
        assert!(active.messages.iter().any(|message| message.plain_text()==Some("effective companion")));
        assert!(!serde_json::to_string(record).unwrap().contains("draft:"));
        let prompts = memory.composer_history(&source).await.unwrap().prompts;
        assert_eq!(prompts.len(),1);
        assert_eq!(prompts[0].text,draft.text);
        assert!(harness.retry_last(&cancel).await.unwrap().reused);
        assert_eq!(provider.requests().len(),requests.len());
        assert!(receive.try_recv().is_err());
        let fork = harness.fork_session(&source,&record.node_id,"later").await.unwrap();
        assert_eq!(memory.public_transcript_page(&fork,None,10).await.unwrap().records,page.records);
        harness.run("next request").await.unwrap();
        // The public transcript is an array of typed projections in the
        // instructions. Private exchanges and current inputs use messages.
        let public = question.messages(&response.text).iter()
            .map(|message|message.prompt_projection().to_string()).collect::<Vec<_>>().join(",");
        for request in &provider.requests()[requests.len()..] {
            assert!(request.instructions.contains(&public));
            assert!(!request.instructions.contains("Original wording?"));
            assert!(request.instructions.contains("effective companion"));
            assert!(!request.instructions.contains("and include tests"));
        }
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    }).await
}

#[tokio::test]
async fn public_question_submitted_before_a_racing_stop_is_checkpointed_once() {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{ToolReviews, questions::Answer};
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(ScriptedProvider::new(
            Script::SpeakingQuestion,
            String::new(),
        ));
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let session = harness.session.id.clone();
        let inbox = TurnInbox::new(&session, "question-race");
        let (questions, mut receive) = mpsc::channel(1);
        let cancel = CancellationToken::new();
        let submit = harness.run_interactive_with_reviews(
            "first",
            None,
            &inbox,
            &cancel,
            ToolReviews {
                questions: Some(&questions),
                ..Default::default()
            },
        );
        let stop = async {
            let request = tokio::time::timeout(Duration::from_secs(60), receive.recv())
                .await
                .expect("no foreground question")
                .unwrap();
            // No yield between these operations. Both signals are ready
            // when the serial tool next polls its foreground receiver.
            assert!(
                request
                    .reply
                    .send(Answer::Accept(vec!["already submitted".into()]))
                    .is_ok()
            );
            cancel.cancel();
        };
        let (result, ()) = tokio::join!(submit, stop);
        assert!(crate::turn_was_cancelled(&result.unwrap_err()));
        let page = memory
            .public_transcript_page(&session, None, 10)
            .await
            .unwrap();
        assert!(page.pending.is_none());
        let [PublicTranscriptEntry::Turn { record }] = page.records.as_slice() else {
            panic!("expected the interrupted turn")
        };
        assert_eq!(
            record.settlement,
            kuru_memory::PublicTurnSettlement::Interrupted
        );
        let [response] = record.additions() else {
            panic!("missing or duplicated answer")
        };
        assert_eq!(response.text, "already submitted");
        assert_eq!(
            response.question.as_ref().unwrap().prompt,
            "Original wording?"
        );
        assert!(
            memory
                .composer_history(&session)
                .await
                .unwrap()
                .prompts
                .is_empty()
        );
        assert_eq!(
            provider
                .requests()
                .iter()
                .filter(|r| r.instructions.contains("Phase: speak and act"))
                .count(),
            1
        );
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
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
            inbox.take_outcomes().unwrap().as_slice(),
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
