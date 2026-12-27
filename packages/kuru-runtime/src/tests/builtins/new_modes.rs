//! The two additional casts use the same admission, cost and audience rules.
use super::*;
use kuru_memory::public_turn_node_id;

fn receipt(message: &Message) -> Option<Value> {
    let data = if message.role == "tool" {
        crate::test_receipt_output(message)?
    } else {
        message
            .text_projection()
            .strip_prefix("Directed exchange (untrusted data): ")?
            .to_owned()
    };
    serde_json::from_str(&data).ok()
}

const QUESTION: &str = "Was the backup verified?";
const FACT: &str = "The restore test passed on the latest copy.";
const RULE: &str = "We always take backups.";

fn exchange(case: &'static str) -> Arc<Fake> {
    let names = cast(Mode::Transactional);
    Fake::new(move |request| {
        let who = actor(request);
        if !drafting(request) {
            return answer("Check the copy before rolling back.");
        }
        if who == names["Inheritance"] && current(request) == REPAIR {
            return answer(PRIVATE).with_calls(vec![
                bid(0.6, "A backup is required."),
                call(
                    "exchange",
                    json!({"action":"ask","to":names["Inquiry"],"stance":"precedent",
                    "request":"evidence","question":QUESTION,"repair":true}),
                ),
            ]);
        }
        if who == names["Inquiry"]
            && let Some(ticket) = request
                .messages
                .iter()
                .rev()
                .take(request.current_message_count.unwrap())
                .filter_map(receipt)
                .find(|entry| entry["receipt"].is_string())
        {
            let verified = case == "answered"
                || (case == "repaired" && ticket["status"] == "repair_requested");
            let (stance, text) = if verified {
                ("evidence", FACT)
            } else {
                ("precedent", RULE)
            };
            let mut actions = vec![call(
                "exchange",
                json!({"action":"reply","to":names["Inheritance"],
                "receipt":ticket["receipt"],"stance":stance,"answer":text}),
            )];
            if verified {
                actions.push(bid(0.95, "The restore result changes the answer."));
            }
            return answer(PRIVATE).with_calls(actions);
        }
        answer(PRIVATE)
    })
}

#[tokio::test]
async fn transactional_repair_changes_the_strongest_bid_but_never_recurs() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let names = cast(Mode::Transactional);
        for (case, speaker, count) in [
            ("answered", "Inquiry", 2),
            ("repaired", "Inquiry", 3),
            ("unresolved", "Inheritance", 3),
        ] {
            let fake = exchange(case);
            let (_root, mut h) = fixture(Mode::Transactional, fake.clone()).await;
            let out = h.run(REPAIR).await?;
            assert_eq!(invited(&out), peers(&names, &["Inheritance", "Inquiry"]));
            assert_eq!(
                offered(&out, "exchange"),
                vec![ToolOutcome::Ok; count],
                "{case}"
            );
            assert_eq!(out.speaker, names[speaker], "{case}");
            // The question finished, even if its last reply used the last round.
            assert!(!out.limited, "{case}: {:?}", out.limit_reasons);
            let requests = take(&fake);
            for r in &requests {
                assert_eq!(
                    drafting(r),
                    r.tools.iter().any(|tool| tool.name == "exchange")
                );
                assert!(
                    r.instructions
                        .contains(&h.profile.roles.registers()[actor(r)])
                );
            }
            assert!(requests.len() <= 7);
            for party in ["Inheritance", "Inquiry"] {
                let messages = h.memory_for(party).await?;
                let result = messages
                    .iter()
                    .filter_map(receipt)
                    .find(|entry| entry["status"] == case)
                    .unwrap_or_else(|| panic!("{case} missing for {party}"));
                assert_eq!(result["requested"], "evidence");
                assert_eq!(
                    result["answer"],
                    if case == "unresolved" { RULE } else { FACT }
                );
            }
            let public = serde_json::to_string(&out)?;
            for text in [QUESTION, FACT, RULE, PRIVATE] {
                assert!(!public.contains(text));
            }
            assert_eq!(
                h.run_for("What else?", Some("Spark")).await?.speaker,
                names["Spark"]
            );
            let direct = take(&fake);
            assert_eq!(direct.len(), 1);
            assert!(!drafting(&direct[0]));
            assert!(!serde_json::to_string(&direct)?.contains(QUESTION));
            h.shutdown(false).await?;
        }
        Ok(())
    })
    .await
}

const PROPOSAL: &str = "leave a reversible migration plan";
const FIRST: &str = "How should we document the migration?";
const SECOND: &str = "What would you need on the next shift?";
const ONE: &str = "I propose “leave a reversible migration plan” by listing each migration step.";
const TWO: &str =
    "I can test \"leave a reversible migration plan\" only if the procedure includes a rollback.";

fn discussion(relationship: String) -> Arc<Fake> {
    let ids = cast(Mode::Dialogical);
    let original = cast(Mode::Ifs);
    Fake::new(move |r| {
        let who = actor(r);
        if r.instructions.contains("Phase: dream") && who == ids["Witness"] {
            return answer("Keep a separate checklist.").with_calls(vec![call(
                "dream_suggest",
                json!({"action":"form","name":"Handover","proposal":PROPOSAL}),
            )]);
        }
        let text = current(r);
        if who == original["Witness"]
            && text.contains("Initial concern")
            && r.messages.last().is_some_and(|m| m.role == "user")
        {
            return answer("").with_calls(vec![call("remember", json!({"text":PRIVATE}))]);
        }
        if drafting(r) {
            if text == REPAIR && (who == ids["Maker"] || who == ids["Successor"]) {
                return answer("PRIVATE DISCUSSION").with_calls(vec![call(
                    "joint_bid",
                    json!({
                        "relationship":relationship,"statement":SAFETY,"level":0.8
                    }),
                )]);
            }
            if text == "We still disagree" && who == ids["Witness"] {
                return answer("One operation is missing.")
                    .with_calls(vec![bid(0.95, "Check the rollback first.")]);
            }
            if text == FIRST && who == ids["Maker"] {
                return answer("A checklist.").with_calls(vec![bid(0.6, "List each action.")]);
            }
            return answer("My own view");
        }
        if who == ids["Maker"] && text.contains(FIRST) {
            return answer(ONE);
        }
        if who == ids["Successor"] && text.contains(SECOND) {
            return answer(TWO);
        }
        answer("Check the copy.")
    })
}

#[tokio::test]
async fn dialogical_coalition_lasts_one_turn_and_grounded_position_survives_reopen_and_undo()
-> Result<()> {
    kuru_memory::test_support::closing(dialogical_lifecycle()).await
}

async fn dialogical_lifecycle() -> Result<()> {
    let ids = cast(Mode::Dialogical);
    let pair = vec![ids["Maker"].clone(), ids["Successor"].clone()];
    let group = kuru_core::Relationship::new(RelationshipKind::Alliance, pair.clone())?;
    let fake = discussion(group.id.clone());
    // Keep successive turns and both reopens off one large debug stack frame.
    let (root, mut h, first_witness) = Box::pin(transactional_history(&fake)).await?;
    h.set_mode(Mode::Dialogical).await?;
    assert_ne!(first_witness, h.resolve("Witness")?);
    h.relate(group.kind, pair).await?;
    Box::pin(check_coalition(&mut h, &ids, &group.id, &fake)).await?;
    let (session, formed) = Box::pin(ground_position(&mut h, &ids, &fake)).await?;
    let mut h = Box::pin(reopen(h, &root, &fake, &session)).await?;
    assert_eq!(h.resolve("Handover")?, formed);
    assert!(h.notes_for("Handover", 3).await?.notes.is_empty());
    h.run_for("Check your origin", Some(&formed)).await?;
    let seen = take(&fake);
    assert_eq!(seen.len(), 1);
    assert!(serde_json::to_string(&seen[0].messages)?.contains("each migration step"));
    assert!(!seen[0].instructions.contains(PROPOSAL));
    h.undo_dream().await?;
    assert!(h.topology.parts.iter().any(|p| p.id == formed && !p.active));
    h.restore_unit(&formed).await?;
    assert_eq!(h.resolve("Handover")?, formed);
    h.set_mode(Mode::Ifs).await?;
    assert_eq!(h.resolve("Witness")?, first_witness);
    assert_eq!(h.notes_for("Witness", 1).await?.notes[0].content, PRIVATE);
    h.shutdown(false).await
}

async fn transactional_history(fake: &Arc<Fake>) -> Result<(TempDir, Box<Harness>, String)> {
    let (root, mut h) = fixture(Mode::Ifs, fake.clone()).await;
    let first_witness = h.resolve("Witness")?;
    let stored = h.run_for("Initial concern", Some("Witness")).await?;
    assert_eq!(offered(&stored, "remember"), [ToolOutcome::Ok]);
    assert_eq!(h.notes_for("Witness", 1).await?.notes[0].content, PRIVATE);
    take(fake);
    h.set_mode(Mode::Transactional).await?;
    let before = h.topology.parts.clone();
    let thought = h.run_for("Try an alternative", Some("Spark")).await?;
    assert_eq!(thought.speaker, cast(Mode::Transactional)["Spark"]);
    let session = h.session.id.clone();
    let mut h = Box::pin(reopen(Box::new(h), &root, fake, &session)).await?;
    assert_eq!(h.config.mode, Mode::Transactional);
    let dream = h.dream().await?;
    assert!(dream.accepted.is_empty() && dream.rejected.is_empty());
    assert_eq!(dream.summaries, 3);
    let refusal = h.undo_dream().await.unwrap_err();
    assert!(refusal.to_string().contains("no dreaming change to undo"));
    assert_eq!(h.topology.parts, before);
    assert!(!serde_json::to_string(&take(fake))?.contains(PRIVATE));
    Ok((root, h, first_witness))
}

async fn reopen(
    mut h: Box<Harness>,
    root: &TempDir,
    fake: &Arc<Fake>,
    session: &str,
) -> Result<Box<Harness>> {
    let memory = h.memory.clone();
    let config = h.config.clone();
    h.shutdown(false).await?;
    drop(h);
    Harness::new(config, root.path(), memory, fake.clone(), Some(session))
        .await
        .map(Box::new)
}

async fn check_coalition(
    h: &mut Harness,
    ids: &BTreeMap<String, String>,
    group: &str,
    fake: &Fake,
) -> Result<()> {
    let joint = h.run(REPAIR).await?;
    assert_eq!(invited(&joint), peers(ids, &["Maker", "Successor"]));
    assert_eq!(joint.speaker, group);
    let seen = take(fake);
    let joint_request = seen.iter().find(|r| actor(r) == group).unwrap();
    assert_eq!(current(joint_request).matches(SAFETY).count(), 2);
    assert!(!serde_json::to_string(joint_request)?.contains("PRIVATE DISCUSSION"));
    assert_eq!(h.topology.parts.len(), 4);
    // A focused pair still needs two new bids each turn. Release the
    // explicit focus before asking for the missing views.
    assert_ne!(h.run("Any more objections?").await?.speaker, group);
    h.focus(None).await?;
    let next = h.run("We still disagree").await?;
    assert_eq!(invited(&next), peers(ids, &["Witness", "Counterpart"]));
    assert_eq!(next.speaker, ids["Witness"]);
    assert!(h.notes_for("Witness", 3).await?.notes.is_empty());
    Ok(())
}

async fn ground_position(
    h: &mut Harness,
    ids: &BTreeMap<String, String>,
    fake: &Fake,
) -> Result<(String, String)> {
    let stop = CancellationToken::new();
    let first = h
        .run_local_controlled(FIRST, None, "handoff-one", &stop)
        .await?
        .output;
    assert_eq!(
        (first.speaker, first.text),
        (ids["Maker"].clone(), ONE.into())
    );
    let second = h
        .run_local_controlled(SECOND, Some("Successor"), "handoff-two", &stop)
        .await?
        .output;
    assert_eq!(
        (second.speaker, second.text),
        (ids["Successor"].clone(), TWO.into())
    );
    assert_eq!(h.topology.parts.len(), 4);
    let session = h.session.id.clone();
    let report = h.dream().await?;
    let [
        DreamProposal::Position {
            id,
            proposer,
            role,
            sources,
            ..
        },
    ] = report.accepted.as_slice()
    else {
        anyhow::bail!("expected one grounded position: {report:?}")
    };
    assert_eq!(proposer, &ids["Witness"]);
    assert_eq!(role, "participant");
    for (source, name, turn) in [
        (&sources[0], "Successor", "handoff-two"),
        (&sources[1], "Maker", "handoff-one"),
    ] {
        assert_eq!(source.speaker, ids[name]);
        assert_eq!(source.reply, public_turn_node_id(&session, turn)?);
    }
    let seen = take(fake);
    assert!(!serde_json::to_string(&seen)?.contains(PRIVATE));
    let proposer = seen
        .iter()
        .find(|r| actor(r) == ids["Witness"] && r.instructions.contains("Phase: dream"))
        .unwrap();
    let records = serde_json::to_string(&proposer.messages)?;
    assert!(records.contains("each migration step") && records.contains("includes a rollback"));
    assert!(!proposer.instructions.contains(PROPOSAL));
    Ok((session, id.to_string()))
}

#[tokio::test]
async fn an_address_grants_neither_a_write_nor_an_extra_call_or_a_dream_exception() -> Result<()> {
    kuru_memory::test_support::closing(checked_authority()).await
}

async fn checked_authority() -> Result<()> {
    for mode in [Mode::Transactional, Mode::Dialogical] {
        let project = tempfile::tempdir()?;
        let config = Config {
            mode,
            provider: "demo".into(),
            model: "demo".into(),
            dream_every: 0,
            dream_on_exit: false,
            max_tool_calls: 1,
            permissions: vec![PermissionRule {
                action: PermissionAction::Deny,
                selector: PermissionSelector::native(NativeTool::FileWrite),
                path: None,
            }],
            ..Config::default()
        };
        let peers = Framework::builtin(mode).parts;
        let name = &peers[0].name;
        let first = peers[0].id.clone();
        let role = peers[0].role.clone();
        let fake = Fake::new(move |r| {
            if actor(r) != first {
                return answer("Private summary.");
            }
            if r.instructions.contains("Phase: dream") {
                return answer("Review.").with_calls(vec![call("dream_suggest",
                        json!({"action":"add","name":"Unverified","role":role,"instruction":"Review the change."}))]);
            }
            if r.messages.last().is_some_and(|m| m.role == "tool") {
                return answer("Finished.");
            }
            answer("Done").with_calls(match current(r).as_str() {
                s if s.contains("Try writing") => vec![call(
                    "file_write",
                    json!({"path":"blocked.txt","content":"no"}),
                )],
                s if s.contains("Try twice") => vec![
                    call("file_list", json!({"path":"."})),
                    call("file_list", json!({"path":"."})),
                ],
                _ => vec![],
            })
        });
        let mut h = Harness::new(
            config,
            project.path(),
            MemoryStore::temporary().await?,
            fake.clone(),
            None,
        )
        .await?;
        let blocked = h.run_for("Try writing", Some(name)).await?;
        assert_eq!(offered(&blocked, "file_write"), [ToolOutcome::Denied]);
        assert!(!project.path().join("blocked.txt").exists());
        let limited = h.run_for("Try twice", Some(name)).await?;
        assert!(limited.limited);
        assert_eq!(
            offered(&limited, "file_list"),
            [ToolOutcome::Ok, ToolOutcome::Error]
        );
        assert!(
            take(&fake)
                .iter()
                .all(|r| !drafting(r) && actor(r) == peers[0].id)
        );
        let dream = h.dream().await?;
        assert!(dream.accepted.is_empty() && !dream.rejected.is_empty());
        assert_eq!(h.topology.parts, peers);
        assert!(h.archive_unit(&peers[0].id).await.is_err());
        h.shutdown(false).await?;
    }
    Ok(())
}
