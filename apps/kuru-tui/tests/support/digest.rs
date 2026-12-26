//! Produce linked notes through a checked fixture mode. The ordinary app
//! can inspect and forget them even though its built-ins never consolidate.
use anyhow::{Context, Result};
use kuru_core::{
    ActorPhase, DeclaredMemory, DigestPolicy, DigestTrigger, Mode, ModeProfile, visibility::Request,
};
use kuru_memory::{MemoryStore, WriteProvenance, Writer};
use std::sync::Arc;

pub async fn seed(store: &MemoryStore, scope: &str, session: &str) -> Result<(String, i64, i64)> {
    let mode = Mode::Ifs;
    let mut profile = ModeProfile::builtin(mode);
    profile.memory = Arc::new(DeclaredMemory {
        digests: Some(DigestPolicy {
            trigger: DigestTrigger::Count { above: 1 },
            substitute: true,
        }),
        ..Default::default()
    });
    let actor = profile.roles.seeds()[2].id.clone();
    let mut writes =
        WriteProvenance::runtime(kuru_runtime::mode_version(&profile), Some(session.into()));
    writes.project = Some(scope.into());
    let candidate = store.begin_candidate("dream").await?;
    let view = candidate.view().with_provenance(writes);
    let owner = view
        .for_actor(
            profile
                .grant(Request {
                    scope,
                    session,
                    actor: &actor,
                    phase: ActorPhase::Dream,
                    completed_turns: 0,
                    view: candidate.branch(),
                })?
                .into(),
        )?
        .authored(&Writer::Part {
            id: actor.clone(),
            member: None,
            instruction_sha256: "a".repeat(64),
        })?;
    owner.note("note", "first source").await?;
    let mut ids = [0, 0];
    for (index, (source, text)) in [
        ("second source", "first digest"),
        ("third source", "later digest"),
    ]
    .into_iter()
    .enumerate()
    {
        owner.note("note", source).await?;
        let draft = owner
            .prepare_digest(None, None)
            .await?
            .context("missing digest sources")?;
        owner
            .record_digest(draft, "fixture-dream", text, None)
            .await?;
        ids[index] = view.notes(owner.grant().notes_namespace(), 1).await?[0].sequence;
    }
    candidate.promote().await?;
    Ok((actor, ids[0], ids[1]))
}
