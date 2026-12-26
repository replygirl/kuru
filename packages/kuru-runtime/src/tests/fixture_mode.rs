//! Three synthetic peers with no built-in framework expectations.

#[tokio::test]
async fn correction_without_history_keeps_the_speakers_exchange_once() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let root = tempfile::tempdir()?;
        std::fs::write(root.path().join("items"), "green-73")?;
        let memory = MemoryStore::temporary().await?;
        let round = AtomicUsize::new(0);
        let provider = Fake::new(move |r| {
            if drafting(r) {
                return answer("read the file");
            }
            match round.fetch_add(1, Ordering::SeqCst) {
                0 => answer("").with_calls(vec![ToolCall {
                    id: "read-items".into(),
                    name: "file_read".into(),
                    arguments: json!({"path":"items"}),
                }]),
                1 => answer("invalid answer 73"),
                _ => answer("73"),
            }
        });
        let mode = profile(&[("visibility.history", json!(false))])?;
        let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
        let token = CancellationToken::new();
        let schema = crate::AnswerSchema::compile(br#"{"type":"integer"}"#)?;
        let checked = h
            .run_headless(
                "read the green code",
                "check-73",
                &Default::default(),
                Some(&schema),
                &token,
            )
            .await?;
        assert_eq!(checked.output.text, "73");
        let retried = h.retry_last(&token).await;
        {
            let requests = provider.requests.lock().unwrap();
            let speaking: Vec<_> = requests.iter().filter(|r| !drafting(r)).collect();
            assert_eq!(speaking.len(), 3);
            let correction = speaking[2];
            assert!(correction.tools.is_empty());
            assert_eq!(actor(correction), actor(speaking[0]));
            let prompt = current(correction);
            for marker in [
                "read the green code",
                "green-73",
                "invalid answer 73",
                "Correct your previous answer",
            ] {
                assert_eq!(prompt.matches(marker).count(), 1, "{marker} in {prompt}");
            }
            assert!(!correction.messages.iter().any(|m| m.role == "tool"));
        }
        assert!(retried?.reused);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    }))
    .await
}
use super::*;
use kuru_core::{
    ModeProfile, Part,
    declaration::{ModeDeclaration, Statement},
};

pub(super) fn profile(items: &[(&str, Value)]) -> Result<ModeProfile> {
    let mut mode = ModeDeclaration::empty(Mode::Freudian);
    let instruction = canonical_peer_instruction("Offer a fixture response")?;
    let peers = ["a", "b", "c"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: "peer".into(),
        active: true,
        instruction: instruction.clone(),
    });
    mode.statements
        .insert("roles.seeds".into(), Statement::Value(json!(peers)));
    for (key, value) in items {
        mode.statements
            .insert((*key).into(), Statement::Value(value.clone()));
    }
    Ok(mode.resolve(16)?)
}

pub(super) async fn open(
    root: &TempDir,
    memory: &MemoryStore,
    profile: ModeProfile,
    provider: Arc<dyn Provider>,
    resume: Option<&str>,
) -> Result<Harness> {
    Harness::new_with_test_profile(
        Config {
            mode: Mode::Freudian,
            provider: "demo".into(),
            model: "demo".into(),
            max_rounds: 3,
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        },
        root.path(),
        memory.clone(),
        provider,
        resume,
        profile,
    )
    .await
}

pub(super) fn actor(r: &CompletionRequest) -> &str {
    let id = r.actor.rsplit('/').next().unwrap();
    // A consultation keeps its own provider slot beside its recipient's.
    id.strip_suffix("#consult").unwrap_or(id)
}

pub(super) fn drafting(r: &CompletionRequest) -> bool {
    r.instructions.contains("Phase: deliberate")
}

pub(super) fn current(r: &CompletionRequest) -> String {
    r.messages
        .iter()
        .rev()
        .take(r.current_message_count.unwrap())
        .map(Message::text_projection)
        .collect()
}
