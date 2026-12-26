//! Three synthetic peers with no built-in framework expectations.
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
