use super::*;
use kuru_memory::RevisionSource;

fn actor(id: &str, instruction: &str) -> Writer {
    Writer::Part {
        id: id.into(),
        member: None,
        instruction_sha256: writers::digest(instruction),
    }
}

#[tokio::test]
async fn inspection_checks_each_exact_writer_without_exposing_membership() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let scope = project_scope(project.path())?;
        let data = kuru_memory::test_support::tempdir()?;
        let options =
            kuru_memory::test_support::warmed_open_options(data.path().to_owned(), scope.clone())
                .await?;
        let memory = MemoryStore::open(options).await?;
        let result = inspect_fixture(&memory, &scope).await;
        memory.close().await?;
        result
    })
    .await
}

async fn inspect_fixture(memory: &MemoryStore, scope: &str) -> Result<()> {
    let profile = ModeProfile::builtin(Mode::Ifs);
    let version = crate::mode_version(&profile);
    let key = checked_state_keys(scope, &profile)?.membership;
    let mut parts = profile.roles.seeds();
    let first = parts[0].id.clone();
    parts[0].instruction = "Retained original".into();
    parts[1].instruction = "PRIVATE-OTHER-WORDING".into();
    let membership = json!({
        "record_format": topology_state::MEMBERSHIP_FORMAT,
        "parts": parts, "relationships": [],
        "changes": {(first.clone()): {
            "revision": Uuid::new_v4(), "standing": "active",
            "cause": "PRIVATE-CAUSE", "received": true
        }}
    });
    memory.put(&key, &membership).await?;
    let legacy = inspect_revision(memory, &memory.revision().await?).await?;
    ensure!(legacy.revision.provenance == RevisionSource::Unrecorded && legacy.writes.is_none());
    let mut writes = WriteProvenance::runtime(version.clone(), Some("original-session".into()));
    let author = actor(&first, "Retained original");
    writes.attribute_state("first", author.clone());
    writes.attribute_state("repeat", author.clone());
    writes.attribute_state("moved", actor(&parts[1].id, "A different version"));
    // Even a coincident ID and digest cannot supply relationship wording.
    writes.attribute_state(
        "relationship",
        Writer::Relationship {
            id: parts[1].id.clone(),
            member: None,
            instruction_sha256: writers::digest(&parts[1].instruction),
        },
    );
    let values = ["first", "repeat", "moved", "relationship", "runtime"]
        .map(|key| (key.to_owned(), json!("PRIVATE-STATE")));
    memory
        .with_provenance(writes.clone())
        .put_many(&values)
        .await?;
    let revision = memory.revision().await?;
    memory
        .put(&key, &json!({"invalid": "PRIVATE-NEW-VERSION"}))
        .await?;
    let before = memory.revision().await?;
    let detail = inspect_revision(memory, &revision).await?;
    ensure!(memory.revision().await? == before);
    ensure!(detail.operation_id.is_some() && detail.writes == Some(writes));
    ensure!(detail.instructions.len() == 3);
    for evidence in &detail.instructions {
        match &evidence.wording {
            InstructionWording::Retained { instruction } => {
                ensure!(evidence.writer == author && instruction == "Retained original");
            }
            InstructionWording::Unavailable { .. } => ensure!(evidence.writer != author),
        }
    }
    let printed = serde_json::to_string(&detail)?;
    ensure!(!printed.contains("PRIVATE") && !printed.contains("received"));
    ensure!(printed.contains(&version.prompts_sha256) && printed.contains("wording was not kept"));
    let mut record = memory.revision_record(&revision, true).await?;
    record.membership.as_mut().unwrap()["parts"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::to_value(&parts[0])?);
    ensure!(
        project(record.clone())?
            .instructions
            .iter()
            .all(|e| matches!(e.wording, InstructionWording::Unavailable { .. }))
    );
    record.membership = Some(json!("PRIVATE-INVALID"));
    ensure!(!format!("{:#}", project(record.clone()).unwrap_err()).contains("PRIVATE"));
    record.membership = None;
    ensure!(
        project(record)?
            .instructions
            .iter()
            .all(|e| matches!(e.wording, InstructionWording::Unavailable { .. }))
    );
    ensure!(inspect_revision(memory, "bad").await.is_err());
    let storage = memory
        .revisions(64)
        .await?
        .into_iter()
        .find(|entry| entry.provenance == RevisionSource::NoMode)
        .context("fixture has no storage revision")?;
    let detail = inspect_revision(memory, &storage.hash).await?;
    ensure!(detail.writes.is_none() && detail.instructions.is_empty());
    Ok(())
}

#[tokio::test]
async fn only_a_retained_voiced_part_in_this_project_can_revert() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::units::{Effect, Kind, Unit};
        let project = tempfile::tempdir()?;
        let foreign = tempfile::tempdir()?;
        let scope = project_scope(project.path())?;
        let mut profile = ModeProfile::builtin(Mode::Ifs);
        let parts = profile.roles.seeds();
        let id = &parts[0].id;
        let data = kuru_memory::test_support::tempdir()?;
        let options =
            kuru_memory::test_support::warmed_open_options(data.path().to_owned(), scope.clone())
                .await?;
        let memory = MemoryStore::open(options).await?;
        let key = checked_state_keys(&scope, &profile)?.membership;
        memory
            .put(
                &key,
                &json!({
                    "record_format": topology_state::MEMBERSHIP_FORMAT,
                    "parts": parts, "relationships": []
                }),
            )
            .await?;
        let notes = profile.locations(&scope, id)?.notes;
        let target = memory.revision().await?;
        memory.append(&notes, "note", "retain this").await?;
        let current = memory.revision().await?;
        let plan = preview_revert(&memory, project.path(), &profile, id, &target).await?;
        let sequence = plan.records[0].sequence;
        let origin = record_origin(
            &memory,
            None,
            profile.mode,
            id,
            RecordKey::Note { sequence },
        )
        .await?;
        ensure!(origin.introduced.revision == current);
        let choices = || RevertChoices {
            forget: vec![sequence],
            ..Default::default()
        };
        ensure!(
            apply_revert(
                &memory,
                foreign.path(),
                &profile,
                &plan,
                &plan.confirmation,
                choices()
            )
            .await
            .is_err()
        );
        let mut wrong = plan.clone();
        wrong.owner.mode = Mode::Freudian;
        ensure!(
            apply_revert(
                &memory,
                project.path(),
                &profile,
                &wrong,
                &wrong.confirmation,
                choices()
            )
            .await
            .is_err()
        );
        // Switching the owner to personal notes cannot reuse consent to
        // change the project record, even through the earlier preview.
        let mut personal = profile.clone();
        personal.memory = std::sync::Arc::new(kuru_core::DeclaredMemory {
            personal: Some(kuru_core::PersonalMemory {
                parts: [id.clone()].into(),
                ..Default::default()
            }),
            ..Default::default()
        });
        ensure!(
            preview_revert(&memory, project.path(), &personal, id, &target)
                .await
                .is_err()
        );
        ensure!(
            apply_revert(
                &memory,
                project.path(),
                &personal,
                &plan,
                &plan.confirmation,
                choices()
            )
            .await
            .is_err()
        );
        profile.units.kinds.insert(
            id.clone(),
            Unit {
                kind: Kind::Drive,
                degree: 0.2,
                effect: Effect::Raise(parts[1].id.clone()),
                voice: None,
            },
        );
        ensure!(
            preview_revert(&memory, project.path(), &profile, id, &target)
                .await
                .is_err()
        );
        ensure!(
            apply_revert(
                &memory,
                project.path(),
                &profile,
                &plan,
                &plan.confirmation,
                choices()
            )
            .await
            .is_err()
        );
        ensure!(memory.revision().await? == current);
        memory.close().await
    })
    .await
}
