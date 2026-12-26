//! Exercise the actual worker, provider boundary, candidate and receipts.
use super::{fixture_mode::*, *};
use crate::{CancellationToken, DreamDecision, DreamOutcome, dream::review::decision_tests::stage};
use kuru_core::ActorPhase;
use kuru_memory::DerivedRecord;

fn digest(request: &CompletionRequest) -> bool {
    request.instructions.contains("Phase: dream digest")
}

#[tokio::test]
async fn digest_count_uses_only_one_actors_older_records_and_undo_retains_it() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(count_steps())).await
}

async fn count_steps() -> Result<()> {
    let root = tempfile::tempdir()?;
    let data = kuru_memory::test_support::tempdir()?;
    let scope = crate::project_scope(root.path())?;
    let options =
        kuru_memory::test_support::warmed_open_options(data.path().join("private"), scope.clone())
            .await?;
    let memory = MemoryStore::open(options).await?;
    let profile = profile(&[(
        "memory.digests",
        json!({"trigger":{"kind":"count","above":16},"substitute":true}),
    )])?;
    let a = profile.locations(&scope, "a")?;
    let b = profile.locations(&scope, "b")?;
    let token = CancellationToken::new();
    let stop = token.clone();
    let provider = Fake::new(move |request| {
        if digest(request) {
            stop.cancel();
            return answer("SOURCE-LINKED DIGEST");
        }
        if request.tools.iter().any(|t| t.name == "dream_suggest") {
            return match actor(request) {
                "a" => answer("This session chose an approach."),
                "b" => answer(" ").with_calls(vec![call("dream_suggest", json!({
                    "action":"add","name":"Observer","role":"peer","instruction":"Observe choices"
                }))]),
                _ => answer(" "),
            };
        }
        answer("ordinary response")
    });
    let mut h = open(&root, &memory, profile, provider.clone(), None).await?;
    h.run("PRIVATE-SESSION-INPUT").await?;
    for id in 1..=17 {
        memory
            .append(&a.notes, "note", &format!("older-note-{id:02}"))
            .await?;
    }
    memory.append(&b.notes, "note", "PRIVATE-B").await?;
    memory.append(&b.notes, "note", "OTHER-B").await?;
    let before = h.notes_for("a", 100).await?.notes;
    assert_eq!(before.len(), 17);
    assert!(h.dream_controlled(&token).await.is_err());
    assert!(token.is_cancelled());
    h.reconcile().await?;
    assert_eq!(h.notes_for("a", 100).await?.notes, before);
    let review = stage(&mut h, None).await?;
    assert_eq!(h.notes_for("a", 100).await?.notes, before);
    assert_eq!(
        h.decide_dream(DreamDecision::Reject(review), &CancellationToken::new())
            .await?,
        DreamOutcome::Rejected
    );
    assert_eq!(h.notes_for("a", 100).await?.notes, before);
    provider.requests.lock().unwrap().clear();
    let invocations = h.session_usage().await?.invocation_count;
    let report = h.dream().await?;
    assert_eq!(h.session_usage().await?.invocation_count - invocations, 4);
    assert_eq!(report.summaries, 2);
    assert_eq!(report.accepted.len(), 1);
    {
        let requests = provider.requests.lock().unwrap();
        let digests: Vec<_> = requests.iter().filter(|r| digest(r)).collect();
        assert_eq!(digests.len(), 1);
        let request = digests[0];
        assert_eq!(actor(request), "a");
        assert!(request.tools.is_empty());
        assert_eq!(request.messages.len(), 1);
        let prompt = current(request);
        assert!(prompt.contains("older-note-01") && prompt.contains("older-note-02"));
        for excluded in [
            "older-note-03",
            "older-note-17",
            "PRIVATE-B",
            "PRIVATE-SESSION-INPUT",
            "This session chose",
        ] {
            assert!(!request.instructions.contains(excluded) && !prompt.contains(excluded));
        }
    }
    let durable = h.notes_for("a", 100).await?.notes;
    assert_eq!(&durable[..17], &before);
    assert!(
        matches!(durable[17].derived.as_deref(), Some(DerivedRecord::Digest { direct, covered, .. }) if direct == &[before[0].sequence,before[1].sequence] && covered.len()==2)
    );
    assert!(matches!(
        durable[18].derived.as_deref(),
        Some(DerivedRecord::Episode { .. })
    ));
    let search = || kuru_memory::SearchRequest::Find {
        query: kuru_memory::SearchQuery::new("SOURCE-LINKED DIGEST".into()),
    };
    let before_undo = memory.search(search()).await?;
    assert_eq!(before_undo.hits.len(), 1);
    assert_eq!(before_undo.hits[0].kind, kuru_memory::SearchKind::Digest);
    h.undo_dream().await?;
    let after_undo = memory.search(search()).await?;
    assert_ne!(after_undo.revision, before_undo.revision);
    assert_eq!(after_undo.hits, before_undo.hits);
    assert_eq!(h.notes_for("a", 100).await?.notes, durable);
    let actor_access = h.actor_memory(&memory, "a", ActorPhase::Speak).await?;
    let context = actor_access.notes(32).await?;
    assert_eq!(context.total_rows, 17);
    assert!(
        context
            .messages
            .iter()
            .any(|m| m.text_projection() == "SOURCE-LINKED DIGEST")
    );
    assert!(
        !context
            .messages
            .iter()
            .any(|m| m.text_projection() == "older-note-01")
    );
    provider.requests.lock().unwrap().clear();
    h.run("later conversation").await?;
    {
        let requests = provider.requests.lock().unwrap();
        let a = requests
            .iter()
            .find(|request| actor(request) == "a")
            .unwrap();
        assert!(a.instructions.contains("SOURCE-LINKED DIGEST"));
        assert!(
            !a.messages
                .iter()
                .any(|m| m.text_projection().contains("older-note-01")
                    || m.text_projection().contains("SOURCE-LINKED DIGEST"))
        );
    }
    let receipt = h
        .forget_displayed_note(Mode::Freudian, "a", before[0].sequence)
        .await?;
    assert_eq!(receipt.remaining_digests, [durable[17].sequence]);
    assert!(receipt.warning.unwrap().contains("may still reflect it"));
    let receipt = h
        .forget_displayed_note(Mode::Freudian, "a", durable[17].sequence)
        .await?;
    assert!(receipt.remaining_digests.is_empty() && receipt.warning.is_none());
    assert!(memory.search(search()).await?.hits.is_empty());
    assert!(
        memory
            .search(kuru_memory::SearchRequest::Open {
                source: before_undo.hits[0].source.clone()
            })
            .await
            .is_err()
    );
    assert!(
        actor_access
            .notes(32)
            .await?
            .messages
            .iter()
            .any(|m| m.text_projection() == "older-note-02")
    );
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn digest_finding_consumes_only_after_success_and_keeps_unsubstituted_sources() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(finding_steps())).await
}

async fn finding_steps() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let profile = profile(&[(
        "memory.digests",
        json!({"trigger":{"kind":"findings","codes":["decision_settled","evidence_changed"]},"substitute":false}),
    )])?;
    let tries = AtomicUsize::new(0);
    let provider = Fake::new(move |request| {
        if !digest(request) {
            return answer(" ");
        }
        if tries.fetch_add(1, Ordering::SeqCst) == 0 {
            return answer(" ");
        }
        answer("changed basis")
    });
    let mut h = open(&root, &memory, profile, provider.clone(), None).await?;
    let scope = crate::project_scope(root.path())?;
    let notes = h.profile.locations(&scope, "a")?.notes;
    memory.append(&notes, "note", "old").await?;
    memory.append(&notes, "note", "current").await?;
    assert!(
        h.finding_tools("a", &[], false)
            .iter()
            .any(|tool| tool.name == "record_finding")
    );
    assert!(h.finding_tools("a", &[], true).is_empty());
    assert!(h.checked_finding("a", json!({"code":"invented"})).is_err());
    assert!(
        h.checked_finding("stranger", json!({"code":"decision_settled"}))
            .is_err()
    );
    assert!(
        h.finding_for("a", json!({"code":"decision_settled"}), true)
            .is_err()
    );
    assert_eq!(h.dream().await?.summaries, 0);
    let (key, row) = h.checked_finding("a", json!({"code":"decision_settled"}))?;
    memory.put(&key, &row).await?;
    assert_eq!(h.dream().await?.summaries, 0);
    let review = stage(&mut h, None).await?;
    assert_eq!(
        h.decide_dream(DreamDecision::Reject(review), &CancellationToken::new())
            .await?,
        DreamOutcome::Rejected
    );
    assert_eq!(h.dream().await?.summaries, 1);
    memory.append(&notes, "note", "additional").await?;
    assert_eq!(h.dream().await?.summaries, 0);
    assert_eq!(
        provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| digest(r))
            .count(),
        3
    );
    let actor = h.actor_memory(&memory, "a", ActorPhase::Speak).await?;
    assert_eq!(actor.notes(16).await?.total_rows, 4);
    let (key, row) = h.checked_finding("a", json!({"code":"evidence_changed"}))?;
    memory.put(&key, &row).await?;
    assert_eq!(h.dream().await?.summaries, 1);
    let current = h.notes_for("a", 16).await?.notes;
    assert_eq!(current.len(), 5);
    let receipt = h
        .forget_displayed_note(Mode::Freudian, "a", current[2].sequence)
        .await?;
    assert_eq!(receipt.remaining_digests, [current[4].sequence]);
    assert_eq!(
        receipt.warning.unwrap(),
        format!("Digest #{} may still reflect it.", current[4].sequence)
    );
    h.shutdown(false).await?;
    memory.close().await
}

/// Stands in for a provider that cannot serve one participant's digest.
struct NoDigest {
    ordinary: Arc<Fake>,
    refused: AtomicUsize,
}

#[async_trait]
impl Provider for NoDigest {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        self.ordinary.models().await
    }
    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        if digest(&request) && actor(&request) == "a" {
            self.refused.fetch_add(1, Ordering::SeqCst);
            anyhow::bail!("digest request unavailable");
        }
        self.ordinary.stream(request, sink).await
    }
}

/// A digest is optional. Its failed request costs that digest, not the
/// reflections and proposals that every participant already made.
#[tokio::test]
async fn a_failed_digest_request_leaves_the_rest_of_the_dream() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(failed_requests())).await
}

async fn failed_requests() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let profile = profile(&[(
        "memory.digests",
        json!({"trigger":{"kind":"count","above":1},"substitute":true}),
    )])?;
    let scope = crate::project_scope(root.path())?;
    let ordinary = Fake::new(|request| {
        if digest(request) {
            // A digest has no tools. This reply is not a usable one.
            if actor(request) == "b" {
                return answer("unusable").with_calls(vec![call("file_read", json!({"path":"x"}))]);
            }
            return answer("SOURCE-LINKED DIGEST");
        }
        if request.tools.iter().any(|t| t.name == "dream_suggest") {
            let reply = answer(&format!("Reflection from {}", actor(request)));
            return if actor(request) == "a" {
                reply.with_calls(vec![call(
                    "dream_suggest",
                    json!({"action":"add","name":"Observer","role":"peer","instruction":"Observe choices"}),
                )])
            } else {
                reply
            };
        }
        answer("ordinary response")
    });
    let provider = Arc::new(NoDigest {
        ordinary,
        refused: AtomicUsize::new(0),
    });
    let mut h = open(&root, &memory, profile.clone(), provider.clone(), None).await?;
    for id in ["a", "b", "c"] {
        for text in ["first", "second"] {
            memory
                .append(&profile.locations(&scope, id)?.notes, "note", text)
                .await?;
        }
    }
    let report = h.dream().await?;
    assert_eq!(provider.refused.load(Ordering::SeqCst), 1);
    assert_eq!(report.accepted.len(), 1);
    assert_eq!(report.rejected.len(), 2, "{:?}", report.rejected);
    for (id, cause) in [
        ("a", "digest request unavailable"),
        ("b", "cannot use tools"),
    ] {
        assert!(
            report
                .rejected
                .iter()
                .any(|line| line.starts_with(&format!("{id}: digest: ")) && line.contains(cause)),
            "{:?}",
            report.rejected
        );
    }
    // Three reflections, and the one digest that worked.
    assert_eq!(report.summaries, 4);
    for (id, digests) in [("a", 0), ("b", 0), ("c", 1)] {
        let notes = h.notes_for(id, 16).await?.notes;
        let recorded = notes
            .iter()
            .filter(|note| matches!(note.derived.as_deref(), Some(DerivedRecord::Digest { .. })))
            .count();
        // Two notes and the reflection, beside any digest.
        assert_eq!((notes.len(), recorded), (3 + digests, digests), "{id}");
    }
    h.shutdown(false).await?;
    memory.close().await
}
