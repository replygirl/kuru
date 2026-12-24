use super::*;
use crate::{compare_wording, mode_version, topology_state::MembershipRecord};
use anyhow::{Context, ensure};
use kuru_core::{
    RelationshipKind,
    declaration::{ModeDeclaration, Statement},
};
use kuru_memory::{StateExpectation, Writer};

const EARLY: &str = "Instruction from an earlier release";

fn earlier_profile() -> Result<ModeProfile> {
    let mut declaration = ModeDeclaration::builtin(config().mode);
    let mut seeds = ModeProfile::builtin(config().mode).roles.seeds();
    for seed in &mut seeds[..2] {
        seed.instruction = kuru_core::canonical_peer_instruction(EARLY)?;
    }
    declaration.statements.insert(
        "roles.seeds".into(),
        Statement::Value(serde_json::to_value(&seeds)?),
    );
    Ok(declaration.resolve(config().max_parts)?)
}

#[tokio::test]
async fn launch_adopts_once_while_a_running_session_keeps_its_previous_wording() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = match Box::pin(exercise(&memory, project.path())).await {
            Ok(resume) => Box::pin(check_reopen(&memory, project.path(), &resume)).await,
            Err(error) => Err(error),
        };
        memory.close().await?;
        result
    })
    .await
}

// Keep the setup and final reopen frames off the stack while two live
// harnesses exercise their direct and joint views on the same owner.
async fn make_earlier_session(
    memory: &MemoryStore,
    project: &Path,
    profile: ModeProfile,
) -> Result<String> {
    let mut other = Harness::new_with_test_profile(
        config(),
        project,
        memory.clone(),
        Arc::new(TaggedProvider::default()),
        None,
        profile,
    )
    .await?;
    let resume = other.session.id.clone();
    other.shutdown(false).await?;
    Ok(resume)
}

async fn exercise(memory: &MemoryStore, project: &Path) -> Result<String> {
    let profile = earlier_profile()?;
    let previous = mode_version(&profile);
    ensure!(
        !compare_wording(memory, project, profile.mode)
            .await?
            .stored_pool
    );
    let old_requests = Arc::new(TaggedProvider::default());
    let mut old = Harness::new_with_test_profile(
        config(),
        project,
        memory.clone(),
        old_requests.clone(),
        None,
        profile.clone(),
    )
    .await?;
    let resume = Box::pin(make_earlier_session(memory, project, profile)).await?;

    let retired = old.topology.parts[0].clone();
    let speaker = old.topology.parts[1].id.clone();
    let mut renamed = old.topology.clone();
    renamed.parts[1].name = "Revised Name".into();
    let key = crate::engine::checked_state_keys(&old.scope, &old.profile)?.membership;
    let row = memory
        .get_versioned(&key)
        .await?
        .context("no original roster")?;
    old.persist_membership(
        renamed,
        StateExpectation::Version(row.version),
        vec![],
        false,
        None,
    )
    .await?;
    let report = old
        .apply_dream(vec![
            DreamProposal::Add {
                name: "Observer".into(),
                role: retired.role,
                instruction: "Keep the added voice intact.".into(),
            },
            DreamProposal::Retire {
                id: retired.id.clone(),
            },
        ])
        .await?;
    ensure!(report.accepted.len() == 2);
    let added = old.resolve("Observer")?;
    let relation = old
        .relate(
            RelationshipKind::Alliance,
            vec![speaker.clone(), added.clone()],
        )
        .await?;
    let notes = old.profile.locations(&old.scope, &speaker)?.notes;
    memory.append(&notes, "note", "a retained note").await?;
    old.run_for("before adoption", Some(&speaker)).await?;
    let prior = memory.revision().await?;
    old_requests.requests.lock().unwrap().clear();

    let preview = compare_wording(memory, project, config().mode).await?;
    ensure!(preview.stored_pool && preview.version != previous);
    ensure!(preview.changed_parts == [retired.id.clone(), speaker.clone()]);
    ensure!(memory.revision().await? == prior);
    let mut expected = old.topology.parts.clone();
    let seeds = ModeProfile::builtin(config().mode).roles.seeds();
    for (part, seed) in expected.iter_mut().zip(&seeds).take(2) {
        ensure!(part.id == seed.id);
        part.instruction.clone_from(&seed.instruction);
    }
    ensure!(!expected[0].active && expected[1].name == "Revised Name");
    let requests = Arc::new(TaggedProvider::default());
    let mut current = Harness::new(
        config(),
        project,
        memory.clone(),
        requests.clone(),
        Some(&resume),
    )
    .await?;
    let adopted = memory.revision().await?;
    let list = memory.revisions(2).await?;
    ensure!(adopted != prior && list[0].hash == adopted && list[1].hash == prior);
    let adoption = memory
        .revision_record(&adopted, false)
        .await?
        .writes
        .context("adoption writer")?;
    ensure!(adoption.writer == Writer::Runtime && adoption.version == preview.version);
    ensure!(current.topology.parts == expected);
    ensure!(current.notes_for(&speaker, 1).await?.notes[0].content == "a retained note");
    let earlier = memory.revision_record(&prior, true).await?;
    let members =
        MembershipRecord::decode(earlier.membership.context("earlier membership")?, false)?;
    ensure!(members.parts[1].instruction.contains(EARLY));
    ensure!(earlier.writes.context("earlier version")?.version == previous);
    ensure!(
        compare_wording(memory, project, config().mode)
            .await?
            .changed_parts
            .is_empty()
    );

    for (session, provider, version, is_older) in [
        (&mut current, requests, &preview.version, false),
        (&mut old, old_requests, &previous, true),
    ] {
        session.run_for("your own view", Some(&speaker)).await?;
        session.focus(Some(&relation.id)).await?;
        *provider.joint.lock().unwrap() = Some(relation.clone());
        let shared = session.run("a joint view").await?;
        *provider.joint.lock().unwrap() = None;
        ensure!(shared.speaker == relation.id);
        let rows = provider.requests();
        let direct = rows
            .iter()
            .find(|r| r.actor.ends_with(&speaker))
            .context("part request")?;
        let joint = rows
            .iter()
            .find(|r| r.actor.ends_with(&relation.id))
            .context("relationship request")?;
        ensure!(direct.instructions.contains(EARLY) == is_older);
        ensure!(joint.instructions.contains(EARLY) == is_older);
        ensure!(direct.instructions.contains(&seeds[1].instruction) != is_older);
        ensure!(
            joint
                .instructions
                .contains(&serde_json::to_string(&seeds[1].instruction)?)
                != is_older
        );
        let record = memory
            .revision_record(&memory.revision().await?, false)
            .await?;
        ensure!(record.writes.context("joint writer")?.version == *version);
    }

    // This fixture isolates wording adoption. Undo retires one member,
    // so a retained session focus would need its own repair on reopen.
    current.focus(None).await?;
    old.undo_dream().await?;
    ensure!(old.topology.parts[0].active);
    ensure!(old.topology.parts[0].instruction == seeds[0].instruction);
    ensure!(old.topology.parts[1].instruction == seeds[1].instruction);
    let archived = old
        .topology
        .parts
        .iter()
        .find(|part| part.id == added)
        .context("missing added part")?;
    ensure!(
        !archived.active
            && archived
                .instruction
                .contains("Keep the added voice intact.")
    );
    ensure!(
        compare_wording(memory, project, config().mode)
            .await?
            .changed_parts
            .is_empty()
    );
    current.shutdown(false).await?;
    old.shutdown(false).await?;
    drop(current);
    drop(old);

    Ok(resume)
}

async fn check_reopen(memory: &MemoryStore, project: &Path, resume: &str) -> Result<()> {
    let before = memory.revision().await?;
    let mut again = Harness::new(
        config(),
        project,
        memory.clone(),
        Arc::new(TaggedProvider::default()),
        Some(resume),
    )
    .await?;
    ensure!(memory.revision().await? == before);
    let session_key = format!("{}/session/{resume}", again.scope);
    let generation = again.session.lifecycle_generation;
    again.shutdown(false).await?;
    drop(again);

    // A later catalog edit still needs its normal repair on resume.
    memory
        .rename_session(resume, generation, "Updated label")
        .await?;
    let before = memory.revision().await?;
    let mut repaired = Harness::new(
        config(),
        project,
        memory.clone(),
        Arc::new(TaggedProvider::default()),
        Some(resume),
    )
    .await?;
    ensure!(memory.revision().await? != before);
    let retained = memory
        .get(&session_key)
        .await?
        .context("missing repaired session")?;
    ensure!(retained["label"] == "Updated label");
    repaired.shutdown(false).await
}
