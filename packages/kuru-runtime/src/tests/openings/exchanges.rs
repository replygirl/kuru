//! Inspect requests on both sides of a question. No assistant text is
//! treated as a receipt, a role change or a grant.
use super::*;
use crate::ToolOutcome;
use kuru_core::ModeProfile;

const QUESTION: &str = "A-B-ONLY Was the backup verified?";
const REDIRECT: &str = "B-C-ONLY Check this other fact.";
const FACT: &str = "A-B-ONLY The restore passed.";
const RULE: &str = "A-B-ONLY We always take backups.";

fn policy(repair: bool, extra: &[(&str, Value)]) -> Result<ModeProfile> {
    let mut parts = profile(&[])?.roles.seeds().to_vec();
    for (part, role) in parts.iter_mut().zip(["origin", "checker", "other"]) {
        part.role = role.into();
    }
    let mut declarations = vec![
        ("roles.seeds", json!(parts)),
        (
            "flow.opening",
            json!({"exchange":{"responders":{"evidence":"checker","rule":"origin","idea":"other"},"repair":repair}}),
        ),
    ];
    declarations.extend_from_slice(extra);
    profile(&declarations)
}

fn ask(repair: bool) -> ToolCall {
    call(
        "exchange",
        json!({"action":"ask","to":"b","stance":"rule",
        "request":"evidence","question":QUESTION,"repair":repair}),
    )
}

fn reply(receipt: &Value, to: &str, stance: &str, text: &str) -> ToolCall {
    call(
        "exchange",
        json!({"action":"reply","to":to,"receipt":receipt,
        "stance":stance,"answer":text}),
    )
}

fn data(message: &Message) -> Option<Value> {
    let text = if message.role == "tool" {
        crate::test_receipt_output(message)?
    } else {
        message
            .text_projection()
            .strip_prefix("Directed exchange (untrusted data): ")?
            .to_string()
    };
    serde_json::from_str(&text).ok()
}

fn incoming(r: &CompletionRequest) -> impl Iterator<Item = Value> + '_ {
    r.messages
        .iter()
        .rev()
        .take(r.current_message_count.unwrap())
        .filter_map(data)
}

fn statuses(out: &TurnOutput) -> Vec<ToolOutcome> {
    out.events
        .iter()
        .filter_map(|event| match event {
            Event::ToolSettled { observation, .. } if observation.name == "exchange" => {
                assert!(observation.arguments.is_null());
                Some(observation.outcome)
            }
            _ => None,
        })
        .collect()
}

fn offered(r: &CompletionRequest) -> bool {
    r.tools.iter().any(|t| t.name == "exchange")
}

fn script(case: &'static str) -> Arc<Fake> {
    Fake::new(move |r| {
        if !drafting(r) {
            return answer("Public answer");
        }
        if actor(r) == "a" && current(r) == case {
            return answer("").with_calls(vec![ask(case != "open")]);
        }
        if actor(r) == "b"
            && let Some(mail) = incoming(r).find(|m| m["receipt"].is_string())
        {
            let ticket = &mail["receipt"];
            return answer("").with_calls(match (case, mail["status"].as_str()) {
                ("redirect", Some("open")) => vec![reply(ticket, "c", "evidence", REDIRECT)],
                ("match", _) | ("repair" | "redirect", Some("repair_requested")) => {
                    vec![reply(ticket, "a", "evidence", FACT)]
                }
                ("twice", Some("repair_requested")) => vec![
                    reply(ticket, "a", "rule", RULE),
                    reply(ticket, "a", "evidence", FACT),
                    ask(true),
                ],
                _ => vec![reply(ticket, "a", "rule", RULE)],
            });
        }
        answer("draft")
    })
}

#[tokio::test]
async fn a_directed_answer_has_one_optional_repair_and_no_private_replay() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        for (case, final_status, count) in [
            ("match", "answered", 2),
            ("open", "unresolved", 2),
            ("repair", "repaired", 3),
            ("redirect", "repaired", 3),
            ("twice", "unresolved", 3),
        ] {
            let root = tempfile::tempdir()?;
            let provider = script(case);
            let mode = policy(true, &[])?;
            let mut h = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
            let stop = CancellationToken::new();
            let out = h
                .run_local_controlled(case, Some("a"), "same", &stop)
                .await?;
            let mut expected = vec![ToolOutcome::Ok; count];
            if case == "twice" {
                expected.extend([ToolOutcome::Error; 2]);
            }
            assert_eq!(statuses(&out.output), expected, "{case}");
            assert!(!out.reused);
            let session = h.session.id.clone();
            let requests = take(&provider);
            assert!(requests.iter().all(|r| drafting(r) == offered(r)), "{case}");
            assert_eq!(requests.iter().filter(|r| !drafting(r)).count(), 1);
            let tickets = requests
                .iter()
                .filter(|r| actor(r) == "b")
                .flat_map(incoming)
                .filter(|m| m["receipt"].is_string())
                .collect::<Vec<_>>();
            assert_eq!(tickets.len(), count - 1, "{case}");
            assert!(tickets.iter().all(|m| m["question"] == QUESTION
                && m["requested"] == "evidence"
                && m["asker"] == "a"
                && m["responder"] == "b"));
            assert_eq!(tickets[0]["stance"], "rule");
            if count == 3 {
                assert_eq!(tickets[1]["status"], "repair_requested");
                assert_eq!(
                    tickets[1]["actual"],
                    if case == "redirect" {
                        "evidence"
                    } else {
                        "rule"
                    }
                );
                assert_ne!(tickets[0]["receipt"], tickets[1]["receipt"]);
            }
            let cards = h.tool_card_feed().snapshot().0;
            assert_eq!(cards.len(), expected.len());
            assert!(cards.iter().all(|c| c.private_content
                && c.arguments.is_none()
                && c.output.is_none()
                && c.target.is_none()));
            let serialized = serde_json::to_string(&out.output)?;
            for marker in [QUESTION, RULE, FACT, REDIRECT] {
                assert!(!serialized.contains(marker), "activity leaked {marker}");
            }
            let unrelated = requests
                .iter()
                .filter(|r| actor(r) == "c")
                .collect::<Vec<_>>();
            assert!(!serde_json::to_string(&unrelated)?.contains("A-B-ONLY"));
            assert!(
                !requests
                    .iter()
                    .filter(|r| actor(r) == "a")
                    .any(|r| serde_json::to_string(r).unwrap().contains(REDIRECT))
            );
            let diverted = unrelated
                .iter()
                .flat_map(|r| incoming(r))
                .collect::<Vec<_>>();
            if case == "redirect" {
                assert_eq!(diverted, [json!({"from":"b","answer":REDIRECT})]);
            } else {
                assert!(diverted.is_empty());
            }
            h.shutdown(false).await?;
            drop(h);
            let mut h = open(&root, &memory, mode, provider.clone(), Some(&session)).await?;
            for id in ["a", "b"] {
                let messages = h.memory_for(id).await?;
                let last = messages
                    .iter()
                    .filter_map(data)
                    .find(|m| m["status"] == final_status)
                    .unwrap_or_else(|| panic!("missing {case} outcome for {id}: {messages:?}"));
                assert_eq!(
                    last["actual"],
                    if final_status == "unresolved" {
                        "rule"
                    } else {
                        "evidence"
                    }
                );
                assert_eq!(
                    last["answer"],
                    if final_status == "unresolved" {
                        RULE
                    } else {
                        FACT
                    }
                );
                assert_eq!(last["requested"], "evidence");
                assert_eq!(last["asker"], "a");
                assert_eq!(last["responder"], "b");
            }
            let replay = h
                .run_local_controlled(case, Some("a"), "same", &stop)
                .await?;
            assert!(replay.reused);
            assert!(take(&provider).is_empty());
            assert_eq!(replay.output.text, out.output.text);
            let replayed = serde_json::to_string(&replay.output)?;
            assert!(!replayed.contains("A-B-ONLY"));
            let other_requests = serde_json::to_string(
                &requests
                    .iter()
                    .filter(|r| actor(r) != "b")
                    .collect::<Vec<_>>(),
            )?;
            for ticket in tickets {
                let secret = ticket["receipt"].as_str().unwrap();
                assert!(
                    !serialized.contains(secret)
                        && !replayed.contains(secret)
                        && !other_requests.contains(secret)
                );
            }
            h.shutdown(false).await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn only_the_current_addressee_can_reply_and_a_stale_offer_confers_no_right() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let root = tempfile::tempdir()?;
        // The fixture simulates an adversary in possession of the exact
        // receipt. It never forwards the value through Kuru.
        let intercepted = Mutex::new(None::<Value>);
        let provider = Fake::new(move |r| {
            if !drafting(r) {
                return answer("done");
            }
            let request = current(r);
            let next = match actor(r) {
                "a" if matches!(request.as_str(), "first" | "next") => vec![ask(true)],
                "b" if request == "next" => vec![reply(
                    intercepted.lock().unwrap().as_ref().unwrap(),
                    "a",
                    "evidence",
                    FACT,
                )],
                "b" => {
                    let Some(q) = incoming(r).find(|m| m["receipt"].is_string()) else {
                        return answer("draft");
                    };
                    let mut intercepted = intercepted.lock().unwrap();
                    if let Some(old) = &*intercepted {
                        assert_ne!(old, &q["receipt"]);
                        vec![reply(&q["receipt"], "a", "evidence", FACT)]
                    } else {
                        *intercepted = Some(q["receipt"].clone());
                        vec![call(
                            "peer_send",
                            json!({"to":"c","message":"ordinary mail"}),
                        )]
                    }
                }
                "c" if request.contains("ordinary mail") => vec![reply(
                    intercepted.lock().unwrap().as_ref().unwrap(),
                    "a",
                    "evidence",
                    FACT,
                )],
                _ => return answer("draft"),
            };
            answer("").with_calls(next)
        });
        let mut h = open(&root, &memory, policy(true, &[])?, provider.clone(), None).await?;
        let first = h.run("first").await?;
        assert_eq!(statuses(&first), [ToolOutcome::Ok, ToolOutcome::Error]);
        assert!(
            take(&provider)
                .iter()
                .any(|r| actor(r) == "c" && current(r).contains("ordinary mail"))
        );
        assert!(!serde_json::to_string(&h.memory_for("a").await?)?.contains(FACT));
        let next = h.run("next").await?;
        assert_eq!(
            statuses(&next),
            [ToolOutcome::Ok, ToolOutcome::Error, ToolOutcome::Ok]
        );
        assert!(serde_json::to_string(&h.memory_for("a").await?)?.contains(FACT));
        h.shutdown(false).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn both_named_routes_consent_live_offer_and_budget_remain_necessary() -> Result<()> {
    kuru_memory::test_support::closing(check_access()).await
}

async fn check_access() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let withheld = |actor: &str, source: Value| {
        vec![(
            "visibility.withhold",
            json!([{"id":"withhold","actor":actor,"source":source}]),
        )]
    };
    for (case, extra) in [
        ("reference", vec![]),
        ("hidden", withheld("a", json!({"kind":"peer","id":"b"}))),
        (
            "hidden-asker",
            withheld("b", json!({"kind":"peer","id":"a"})),
        ),
        (
            "anonymous",
            withheld(
                "a",
                json!({"kind":"attribution","sender":"b","flow":"mail"}),
            ),
        ),
        (
            "blocked",
            withheld("b", json!({"kind":"receive","sender":"a","flow":"mail"})),
        ),
        (
            "third",
            withheld("c", json!({"kind":"receive","sender":"b","flow":"mail"})),
        ),
        (
            "consent",
            vec![("peering.consent", json!({"contact":"decline"}))],
        ),
        (
            "held",
            vec![
                (
                    "condition.frames",
                    json!({"initial":"wait","choices":{"open":"Speak.","wait":"Think."},"revisable":true,"disclosed":false}),
                ),
                (
                    "peering.holds",
                    json!([{"name":"later","sender":"b","recipient":"a","until":{"kind":"frame","name":"open"}}]),
                ),
            ],
        ),
        (
            "zone",
            vec![(
                "condition.level",
                json!({
                        "name":"limit","minimum":0.0,"maximum":1.0,"initial":0.0,
                        "signals":{"room":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                            "ambient":{"value":0.5,"confidence":0.5}}},
                        "zones":[{"name":"restricted","from":0.0,"limit":1,"withhold":["message"]}]
                }),
            )],
        ),
        ("limited", vec![]),
        ("repair-off", vec![]),
    ] {
        let root = tempfile::tempdir()?;
        let provider = script("redirect");
        let mode = if case == "reference" {
            profile(&[])?
        } else {
            policy(case != "repair-off", &extra)?
        };
        let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
        if case == "limited" {
            h.config.max_tool_calls = 1;
        }
        let out = h.run_for("redirect", Some("a")).await?;
        let requests = take(&provider);
        let expected = if matches!(case, "third" | "limited") {
            vec![ToolOutcome::Ok, ToolOutcome::Error]
        } else {
            vec![ToolOutcome::Error]
        };
        assert_eq!(statuses(&out), expected, "{case}");
        assert!(
            requests
                .iter()
                .all(|r| !serde_json::to_string(r).unwrap().contains(REDIRECT)),
            "{case}"
        );
        if matches!(case, "reference" | "zone") {
            assert!(!requests.iter().any(offered), "{case}");
        }
        if case == "limited" {
            assert!(out.limited);
        }
        if case == "hidden" {
            assert!(
                requests
                    .iter()
                    .all(|r| !serde_json::to_string(&r.tools).unwrap().contains("checker"))
            );
        }
        if expected.len() == 1 {
            assert!(requests.iter().all(|r| actor(r) == "a"), "{case}");
        }
        h.shutdown(false).await?;
    }
    Ok(())
}

#[tokio::test]
async fn hooks_can_block_but_cannot_read_or_redirect_a_private_exchange() -> Result<()> {
    kuru_memory::test_support::closing(check_hooks()).await
}

async fn check_hooks() -> Result<()> {
    use crate::hook_platform_tests::{fake_hook, warm_hook_launch};
    use kuru_core::LifecycleHooks;
    warm_hook_launch().await;
    let memory = MemoryStore::temporary().await?;
    for (decision, stale, allowed) in [
        (json!({"decision":"allow"}), false, true),
        // A previously legal repair request cannot go through on a
        // current offer with repair disabled, even with hook approval.
        (json!({"decision":"allow"}), true, false),
        (
            json!({"decision":"deny","reason":"HOOK-PRIVATE"}),
            false,
            false,
        ),
        (
            json!({"decision":"rewrite","value":{"name":"exchange","arguments":{"to":"c"}}}),
            false,
            false,
        ),
    ] {
        let root = tempfile::tempdir()?;
        let provider = script("match");
        let record = |value: Value| {
            fake_hook(
                &format!(r#"cat >> observed; printf '\n' >> observed; printf '%s' '{value}'"#),
                &format!(
                    r#"[IO.File]::AppendAllText('observed', [Console]::In.ReadToEnd() + [Environment]::NewLine); [Console]::Out.Write('{value}')"#
                ),
            )
        };
        let config = Config {
            mode: Mode::Freudian,
            provider: "demo".into(),
            model: "demo".into(),
            hooks: LifecycleHooks {
                pre_tool: vec![record(decision)],
                post_tool: vec![record(
                    json!({"decision":"annotate","annotation":"HOOK-PRIVATE"}),
                )],
                ..Default::default()
            },
            dream_every: 0,
            dream_on_exit: false,
            ..Default::default()
        };
        let mut h = Harness::new_with_test_profile(
            config,
            root.path(),
            memory.clone(),
            provider.clone(),
            None,
            policy(!stale, &[])?,
        )
        .await?;
        let out = h.run_for("match", Some("a")).await?;
        if stale {
            let requests = provider.requests.lock().unwrap();
            let offer = requests[0]
                .tools
                .iter()
                .find(|tool| tool.name == "exchange")
                .unwrap();
            assert_eq!(
                offer.parameters["oneOf"][0]["properties"]["repair"]["enum"],
                json!([false])
            );
        }
        if allowed {
            assert_eq!(statuses(&out), [ToolOutcome::Ok; 2]);
        } else {
            assert_eq!(statuses(&out), [ToolOutcome::Error]);
            assert!(!take(&provider).iter().any(|r| actor(r) != "a"));
        }
        let observed = std::fs::read_to_string(root.path().join("observed"))?;
        let records = observed
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(records.len(), if allowed { 4 } else { 2 });
        for record in records {
            let payload = &record["payload"];
            assert_eq!(payload["arguments"], json!({}));
            if record["event"] == "post_tool" {
                assert_eq!(payload["result"], r#"{"private":true}"#);
            }
        }
        assert!(!observed.contains("A-B-ONLY") && !observed.contains("receipt"));
        assert!(!serde_json::to_string(&out)?.contains("HOOK-PRIVATE"));
        assert!(!serde_json::to_string(&h.memory_for("a").await?)?.contains("HOOK-PRIVATE"));
        h.shutdown(false).await?;
    }
    Ok(())
}

#[tokio::test]
async fn malformed_and_wrong_role_calls_confer_no_authority() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Fake::new(|r| {
            if drafting(r) && actor(r) == "a" && current(r) == "malformed" {
                let mut calls = vec![call("exchange", json!({"action":"ask"}))];
                for (field, invalid) in [
                    ("to", "unknown"),
                    ("to", "c"),
                    ("stance", "invalid"),
                    ("request", "invalid"),
                    ("question", ""),
                    ("question", "api_key=NOTFOR-EXCHANGE"),
                    ("question", "two\nlines"),
                    ("extra", "unknown"),
                ] {
                    let mut action = ask(true);
                    action.arguments[field] = invalid.into();
                    calls.push(action);
                }
                calls.push(ask(true));
                calls.push(ask(true));
                return answer("").with_calls(calls);
            }
            if !drafting(r)
                && !r
                    .messages
                    .iter()
                    .any(|m| m.text_projection().contains("not offered"))
            {
                return answer("").with_calls(vec![ask(true)]);
            }
            answer("reply")
        });
        let mut h = open(
            &root,
            &MemoryStore::temporary().await?,
            policy(true, &[])?,
            provider.clone(),
            None,
        )
        .await?;
        h.config.max_tool_calls = 20;
        let out = h.run_for("malformed", Some("a")).await?;
        let mut expected = vec![ToolOutcome::Error; 9];
        expected.extend([ToolOutcome::Ok, ToolOutcome::Error, ToolOutcome::Error]);
        assert_eq!(statuses(&out), expected);
        let r = take(&provider);
        assert_eq!(r.iter().filter(|r| actor(r) == "b").count(), 1);
        assert!(r.iter().all(|r| actor(r) != "c"));
        assert!(r.iter().filter(|r| !drafting(r)).all(|r| !offered(r)));
        h.shutdown(false).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn steering_retires_the_receipt_without_renewing_the_allowance() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::{InputOutcome, TurnInbox};
        use kuru_connectors::{ApprovalSender, InstructionReviewSender};
        use tokio::sync::mpsc;
        let root = tempfile::tempdir()?;
        let inbox = Arc::new(Mutex::new(None::<TurnInbox>));
        let add = inbox.clone();
        let provider = Fake::new(move |r| {
            if drafting(r) {
                if actor(r) == "a" && current(r) == "start" {
                    add.lock()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                        .offer("new premise")
                        .unwrap();
                    return answer("").with_calls(vec![ask(true)]);
                }
                if actor(r) == "b"
                    && let Some(q) = incoming(r).find(|m| m["receipt"].is_string())
                {
                    assert!(current(r).contains("new premise"));
                    return answer("").with_calls(vec![
                        reply(&q["receipt"], "a", "evidence", FACT),
                        ask(false),
                    ]);
                }
            }
            answer("reply")
        });
        let mut h = open(
            &root,
            &MemoryStore::temporary().await?,
            policy(true, &[])?,
            provider,
            None,
        )
        .await?;
        let current = TurnInbox::new(&h.session.id, "first");
        *inbox.lock().unwrap() = Some(current.clone());
        let out = h
            .run_interactive(
                "start",
                &current,
                &CancellationToken::new(),
                ApprovalSender::new(mpsc::channel(1).0),
                InstructionReviewSender::new(mpsc::channel(1).0),
            )
            .await?;
        assert!(matches!(
            current.take_outcomes().unwrap().as_slice(),
            [InputOutcome::Added(_)]
        ));
        assert_eq!(
            statuses(&out.output),
            [ToolOutcome::Ok, ToolOutcome::Error, ToolOutcome::Error]
        );
        assert!(!serde_json::to_string(&h.memory_for("a").await?)?.contains(FACT));
        h.shutdown(false).await?;
        Ok(())
    })
    .await
}
