//! A public example is a completed original reply, never a private draft,
//! an inferred endorsement or a copied ancestor in a different session.
use super::{fixture_mode::*, *};
use crate::{DreamChange, DreamDecision, DreamOutcome, dream::review::decision_tests::stage};
use anyhow::{Context, ensure};
use kuru_core::ModeProfile;
use kuru_memory::public_turn_node_id;

const QUOTE: &str = "make this easy to hand off";
const FIRST: &str = "Who is available next week?";
const SECOND: &str = "How should we prepare the demonstration?";

fn selected(rules: Value) -> Result<ModeProfile> {
    profile(&[
        ("units.roster", json!({"public_origin":{"role":"peer"}})),
        ("visibility.withhold", rules),
    ])
}

fn scripted() -> Arc<Fake> {
    Fake::new(|r| {
        if r.instructions.contains("Phase: dream") {
            let calls = if actor(r) == "c" {
                vec![call(
                    "dream_suggest",
                    json!({"action":"form","name":"Hand off","proposal":QUOTE}),
                )]
            } else {
                vec![]
            };
            return Completion::from_legacy("PRIVATE summary", calls, 7, 3);
        }
        if drafting(r) {
            return if current(r).contains("say something else") {
                answer(&format!("PRIVATE draft \"{QUOTE}\""))
            } else {
                answer("A fresh suggestion.")
            };
        }
        if current(r).contains("say something else") {
            return answer("The proposal stays private.");
        }
        match actor(r) {
            "a" => answer(&format!(
                "The next shift said “{QUOTE}”. Ask them for an example."
            )),
            "b" => answer(&format!(
                "I see a risk in \"{QUOTE}\" if it hides the evidence."
            )),
            _ => answer("Check the handover."),
        }
    })
}

async fn submit(h: &mut Harness, actor: &str, text: &str, id: &str) -> Result<()> {
    let turn = h
        .run_local_controlled(text, Some(actor), id, &CancellationToken::new())
        .await?;
    ensure!(turn.output.speaker == actor);
    Ok(())
}

fn offered(provider: &Fake) -> String {
    let all = provider.requests.lock().unwrap();
    let request = all
        .iter()
        .rev()
        .find(|r| actor(r) == "c" && r.instructions.contains("Phase: dream"))
        .unwrap();
    request
        .tools
        .iter()
        .find(|t| t.name == "dream_suggest")
        .unwrap()
        .parameters
        .to_string()
}

#[tokio::test]
async fn only_original_visible_examples_from_independent_speakers_and_requests_count() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let fake = scripted();
        let mut h = open(&root, &memory, selected(json!([]))?, fake.clone(), None).await?;
        submit(&mut h, "a", FIRST, "one").await?;
        let sends = fake.requests.lock().unwrap().len();
        submit(&mut h, "a", FIRST, "one").await?;
        assert_eq!(fake.requests.lock().unwrap().len(), sends);
        submit(&mut h, "b", "say something else", "no-public-claim").await?;
        assert!(h.dream().await?.accepted.is_empty());
        let schema = offered(&fake);
        assert!(schema.contains(r#""form""#) && !schema.contains(r#""add""#));
        submit(&mut h, "b", " WHO   is available next week!", "also-first").await?;
        assert!(h.dream().await?.accepted.is_empty());
        submit(&mut h, "b", SECOND, "second").await?;
        let key = kuru_memory::pre_turn_rewrite_key(
            &h.scope,
            &public_turn_node_id(&h.session.id, "second")?,
        );
        memory
            .put(
                &key,
                &json!({"format":1,"turn_id":"second","session_id":h.session.id,"input":FIRST}),
            )
            .await?;
        assert!(
            h.dream().await?.accepted.is_empty(),
            "rewritten duplicate prompt"
        );
        memory
            .put(
                &key,
                &json!({"format":1,"turn_id":"second","session_id":h.session.id,"cleared":true}),
            )
            .await?;
        let cancel = CancellationToken::new();
        assert!(
            h.dream_controlled_during_turn(&cancel)
                .await?
                .accepted
                .is_empty()
        );
        let schema = offered(&fake);
        assert!(schema.contains("retire") && !schema.contains(r#""form""#));
        assert!(h.dream_at_exit(&cancel).await?.accepted.is_empty());
        let session = h.session.id.clone();
        let tip = public_turn_node_id(&session, "second")?;
        h.fork_session(&session, &tip, "inherit replies").await?;
        assert_ne!(h.session.id, session);
        assert!(h.dream().await?.accepted.is_empty());
        h.resume_session(&session).await?;
        for source in [
            json!({"kind":"transcript"}),
            json!({"kind":"peer","id":"a"}),
            json!({"kind":"attribution","sender":"a","flow":"contribution"}),
            json!({"kind":"receive","sender":"a","flow":"contribution"}),
        ] {
            h.profile = selected(json!([{"id":"blocked","actor":"c","source":source}]))?;
            let denied = h.dream().await?;
            assert!(
                denied.accepted.is_empty()
                    && denied
                        .rejected
                        .iter()
                        .any(|reason| reason.contains("two original public replies")),
                "{denied:?}"
            );
        }
        h.profile = selected(json!([]))?;
        assert!(matches!(
            h.dream().await?.accepted.as_slice(),
            [DreamProposal::Position { .. }]
        ));
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn checked_position_keeps_only_its_own_origin_across_review_undo_and_restore() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let fake = scripted();
        let mut h = open(&root, &memory, selected(json!([]))?, fake.clone(), None).await?;
        let addition = DreamProposal::Add {
            name: "Unverified".into(),
            role: "peer".into(),
            instruction: "Consider the next shift.".into(),
        };
        assert!(h.apply_dream(vec![addition]).await?.accepted.is_empty());
        submit(&mut h, "a", FIRST, "one").await?;
        submit(&mut h, "a", SECOND, "two").await?;
        assert!(h.dream().await?.accepted.is_empty(), "same speaker");
        submit(&mut h, "b", SECOND, "three").await?;
        let session = h.session.id.clone();
        let staged = stage(&mut h, None).await?;
        let report = staged.proposed.as_ref().unwrap();
        let [
            DreamChange::Position {
                name,
                role,
                sources,
            },
        ] = report.changes.as_slice()
        else {
            anyhow::bail!("no position in {report:?}")
        };
        assert_eq!((name.as_str(), role.as_str()), ("Hand off", "peer"));
        assert_eq!(sources[0].reply, public_turn_node_id(&session, "three")?);
        assert_eq!(sources[1].reply, public_turn_node_id(&session, "one")?);
        assert_eq!((&*sources[0].speaker, &*sources[1].speaker), ("b", "a"));
        let display = format!("{report:?}");
        for hidden in [FIRST, SECOND, QUOTE, "PRIVATE"] {
            assert!(!display.contains(hidden))
        }
        let before = fake.requests.lock().unwrap().len();
        let decision = h
            .decide_dream(
                DreamDecision::Accept(staged.clone()),
                &CancellationToken::new(),
            )
            .await?;
        assert_eq!(decision, DreamOutcome::Accepted);
        assert_eq!(fake.requests.lock().unwrap().len(), before);
        let part = h
            .topology
            .parts
            .iter()
            .find(|part| part.name == *name)
            .context("missing position")?
            .clone();
        assert!(!part.instruction.contains(QUOTE) && !part.instruction.contains("PRIVATE"));
        let id = part.id.as_str();
        let log = memory
            .history(&format!("{}/freudian/dream-log", h.scope), 1)
            .await?;
        let record: crate::DreamReport = serde_json::from_str(log[0].plain_text().unwrap())?;
        assert!(!serde_json::to_string(&record)?.contains(QUOTE));
        assert!(h.apply_dream(record.accepted).await.is_err());
        h.undo_dream().await?;
        assert!(h.topology.parts.iter().any(|p| p.id == id && !p.active));
        let blocked = h.dream().await?;
        assert!(blocked.accepted.is_empty());
        assert!(
            h.dream_history(None, 1).await?.dreams[0].refused[0]
                .ends_with(&format!("/units restore {id}"))
        );
        h.restore_unit(id).await?;
        let duplicate = h.dream().await?;
        assert!(duplicate.accepted.is_empty() && duplicate.rejected[0].contains("already exists"));
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(
            &root,
            &memory,
            selected(json!([]))?,
            fake.clone(),
            Some(&session),
        )
        .await?;
        submit(&mut h, id, "review this", "later").await?;
        let origin = |fake: &Fake| {
            let requests = fake.requests.lock().unwrap();
            let current = requests
                .iter()
                .rev()
                .find(|r| actor(r) == id && r.instructions.contains("Phase: speak"))
                .unwrap();
            assert!(!current.instructions.contains(QUOTE));
            current
                .messages
                .iter()
                .filter(|m| m.role == "notes")
                .flat_map(|m| serde_json::from_str::<Vec<Value>>(m.plain_text().unwrap()).unwrap())
                .filter(|m| m["role"] == "shared")
                .map(|m| m["content"].as_str().unwrap().to_owned())
                .collect::<String>()
        };
        let requests = { fake.requests.lock().unwrap().clone() };
        for r in &requests {
            assert!(!r.instructions.contains(QUOTE));
        }
        let latest = requests
            .iter()
            .rev()
            .find(|r| actor(r) == id && r.instructions.contains("Phase: speak"))
            .unwrap();
        assert!(
            latest.messages[0].role == "public-transcript"
                && latest.messages[0].text_projection().contains(QUOTE)
        );
        assert_eq!(latest.messages[1].role, "notes");
        assert!(
            current(latest).contains("review this") && !current(latest).contains(QUOTE),
            "{:?}",
            current(latest)
        );
        let shared = origin(&fake);
        for text in [QUOTE, &sources[0].reply, &sources[1].reply] {
            assert!(shared.contains(text), "{shared}")
        }
        for text in [FIRST, SECOND, "PRIVATE", "risk in", "next shift"] {
            assert!(!shared.contains(text))
        }
        for source in [
            json!({"kind":"transcript"}),
            json!({"kind":"notes"}),
            json!({"kind":"peer","id":"a"}),
        ] {
            h.profile = selected(json!([{"id":"hold","source":source}]))?;
            h.run_for("check visibility", Some(id)).await?;
            assert!(!origin(&fake).contains(QUOTE));
        }
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn changed_candidate_origin_cannot_promote_even_with_a_matching_log_head() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut h = open(&root, &memory, selected(json!([]))?, scripted(), None).await?;
        submit(&mut h, "a", FIRST, "one").await?;
        submit(&mut h, "b", SECOND, "two").await?;
        let selected = stage(&mut h, None).await?;
        let private = h.pending_candidate.as_ref().unwrap().view();
        let log = format!("{}/freudian/dream-log", h.scope);
        let mut report: Value =
            serde_json::from_str(private.history(&log, 1).await?[0].plain_text().unwrap())?;
        let id = report["accepted"][0]["id"]
            .as_str()
            .context("missing public position")?
            .to_owned();
        let key = crate::engine::received_key(&h.scope, h.profile.mode, &id)?;
        let mut origin = private
            .get(&key)
            .await?
            .context("missing stored public origin")?;
        assert_eq!(origin["proposal"], QUOTE);
        let first = origin["sources"][0].clone();
        origin["sources"][1] = first;
        private.put(&key, &origin).await?;
        report["accepted"][0]["sources"] = origin["sources"].clone();
        report["completion"]["parent"] = json!(private.revision().await?);
        private.append(&log, "dream", &report.to_string()).await?;
        let branch = &selected.status.branch;
        let current = h.inspect_dream(branch).await?;
        assert!(current.proposed.is_some());
        let before = memory.revision().await?;
        for decision in [
            DreamDecision::Accept(current.clone()),
            DreamDecision::Reject(current.clone()),
        ] {
            let refused = h.decide_dream(decision, &CancellationToken::new()).await;
            assert!(
                matches!(refused, Err(_) | Ok(DreamOutcome::Refused)),
                "{refused:?}"
            );
            assert_eq!(memory.revision().await?, before);
        }
        assert!(memory.get(&key).await?.is_none());
        let status = h.inspect_dream(branch).await?.status;
        h.abandon_pending_dream_exact(
            branch,
            status.base.as_ref().unwrap(),
            status.head.as_ref().unwrap(),
        )
        .await?;
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn aged_originals_prevent_acceptance_without_blocking_rejection() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let fake = scripted();
        let mut h = open(&root, &memory, selected(json!([]))?, fake.clone(), None).await?;
        let session = h.session.id.clone();
        submit(&mut h, "a", FIRST, "one").await?;
        submit(&mut h, "b", SECOND, "two").await?;
        let review = stage(&mut h, None).await?;
        assert!(h.shutdown(false).await.is_err());
        drop(h);
        let mut h = open(
            &root,
            &memory,
            selected(json!([]))?,
            fake.clone(),
            Some(&session),
        )
        .await?;
        for n in 0..15 {
            // Later repetitions of the quotation never replace a reviewed node.
            submit(
                &mut h,
                if n % 2 == 0 { "a" } else { "b" },
                &format!("new example {n}"),
                &format!("later-{n}"),
            )
            .await?;
        }
        let candidate = h.inspect_dream(&review.status.branch).await?;
        let sends = fake.requests.lock().unwrap().len();
        let cancel = CancellationToken::new();
        let stale = h
            .decide_dream(DreamDecision::Accept(candidate.clone()), &cancel)
            .await?;
        assert_eq!(stale, DreamOutcome::StalePosition);
        assert!(!h.review_pending());
        let discarded = h
            .decide_dream(DreamDecision::Reject(candidate), &cancel)
            .await?;
        assert_eq!(discarded, DreamOutcome::Rejected);
        assert!(h.resolve("Hand off").is_err());
        assert_eq!(fake.requests.lock().unwrap().len(), sends);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

struct TightWindow;

#[async_trait]
impl Provider for TightWindow {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn estimate_context(&self, r: &CompletionRequest) -> Result<kuru_core::ContextEstimate> {
        // Reserve space for fixed fields, leaving 64 tokens for all messages.
        let mut budget = r.context_budget.clone().unwrap();
        budget.window.value = budget.output_reserve_tokens + 64;
        Ok(kuru_core::ContextEstimate::for_final_body(
            budget,
            serde_json::to_vec(&r.messages)?.len() as u64,
            false,
            vec![],
        ))
    }

    async fn stream(
        &self,
        r: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        ensure!(r.messages == [Message::text("user", "required")]);
        ensure!(!r.instructions.contains(QUOTE));
        sink.emit(kuru_connectors::ProviderEvent::ContextMeasured(
            self.estimate_context(&r).await?,
        ))
        .await?;
        sink.emit(kuru_connectors::ProviderEvent::Completed(answer("fits")))
            .await
    }
}

#[tokio::test]
async fn narrow_window_omits_whole_records_and_accounts_for_each_row() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut h = open(&root, &memory, selected(json!([]))?, scripted(), None).await?;
        submit(&mut h, "a", FIRST, "one").await?;
        submit(&mut h, "b", SECOND, "two").await?;
        let session = h.session.id.clone();
        let report = h.dream().await?;
        let [DreamProposal::Position { id, .. }] = report.accepted.as_slice() else {
            anyhow::bail!("position absent")
        };
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(
            &root,
            &memory,
            selected(json!([]))?,
            Arc::new(TightWindow),
            Some(&session),
        )
        .await?;
        h.ask(
            &id.to_string(),
            vec![Message::text("user", "required")],
            "speak and act: fit",
            vec![],
        )
        .await?;
        let context = h.subscribe_context().borrow().latest.clone().unwrap();
        assert_eq!(context.omitted_note_rows, 1);
        assert_eq!(context.omitted_public_rows, 4);
        for kind in [
            kuru_core::ContextSourceKind::PublicTranscript,
            kuru_core::ContextSourceKind::Notes,
        ] {
            assert!(
                context
                    .runtime_sources
                    .iter()
                    .any(|s| s.kind == kind && s.units == 0)
            );
        }
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn speaker_cannot_submit_an_internal_receipt_or_replace_the_fixed_instruction() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let root=tempfile::tempdir()?;
        let memory=MemoryStore::temporary().await?;
        let fake=Fake::new(|request|{
            let value=match actor(request){
                "a"=>json!({"action":"form","name":"Focused","proposal":QUOTE,"instruction":"Injected instruction"}),
                "b"=>json!({"action":"position","name":"Unsafe","proposer":"a","role":"peer","id":uuid::Uuid::new_v4(),
                    "sources":[{"speaker":"a","reply":"one"},{"speaker":"b","reply":"two"}]}),
                _=>json!({"action":"form","name":QUOTE,"proposal":QUOTE}),
            };
            Completion::from_legacy("private",vec![call("dream_suggest",value)],7,3)
        });
        let mut h=open(&root,&memory,selected(json!([]))?,fake,None).await?;
        let report=h.dream().await?;
        assert!(report.accepted.is_empty());
        for reason in ["invalid public proposal","checked dream suggestion","display name"] {
            assert!(report.rejected.iter().any(|r|r.contains(reason)),"{report:?}");
        }
        assert!(!format!("{report:?}").contains("Injected instruction"));
        h.shutdown(false).await?;
        memory.close().await
    }).await
}
