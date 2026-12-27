//! An existing part keeps one identity and one home. Whatever it reads,
//! writes or undoes in a composition is what it would find on its own.
use super::*;
use kuru_core::ActorPhase;

/// The combined mode with @workshop's existing parts, and @workshop alone.
fn borrowed(project: &Path) -> Result<(Config, Config)> {
    let source = format!("{EXAMPLE}\n\"roles.required\" = {{ value = [\"reviewer\"] }}\n");
    borrowing(project, &source)
}

fn borrowing(project: &Path, member: &str) -> Result<(Config, Config)> {
    let file = COMBINED.replace("\"own\"", "\"existing\"");
    let combined = combination(project, &file, member)?;
    let mut standalone = combined.clone();
    standalone.mode = Mode::authored("workshop")?;
    Ok((combined, standalone))
}

/// Run one case against a project and store of its own.
async fn case<F>(run: impl FnOnce(MemoryStore, std::path::PathBuf) -> F) -> Result<()>
where
    F: std::future::Future<Output = Result<()>>,
{
    let project = tempfile::tempdir()?;
    let (memory, _, _data) = open_memory(project.path()).await;
    let result = Box::pin(run(memory.clone(), project.path().to_owned())).await;
    memory.close().await?;
    result
}

#[tokio::test]
async fn an_existing_part_searches_the_notes_it_wrote_alone() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        use kuru_memory::{SearchQuery, SearchRequest};
        let (combined, standalone) = borrowed(&project)?;
        let (mut single, _) = open(&memory, &project, standalone, None).await?;
        let notes = single.profile.locations(&single.scope, READER)?.notes;
        memory.append(&notes, "note", "orchid ledger").await?;
        single.shutdown(false).await?;
        let (mut h, _) = open(&memory, &project, combined, None).await?;
        for (actor, count) in [(READER, 1), (MAKER, 0)] {
            let own = h.actor_memory(&memory, actor, ActorPhase::Speak).await?;
            let query = SearchQuery::new("orchid".into());
            let page = own.search(SearchRequest::Find { query }).await?;
            ensure!(
                page.hits.len() == count,
                "{actor} found {}",
                page.hits.len()
            );
        }
        h.shutdown(false).await
    }))
    .await
}

#[tokio::test]
async fn an_existing_part_smooths_its_level_with_its_own_reports() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        let source = format!(
            "{EXAMPLE}\n\"facing.source\" = {{ value = {{ report_with_recent = {{ window = 4, weight = 0.75 }} }} }}\n"
        );
        let (combined, _) = borrowing(&project, &source)?;
        // The reader reports a level of 0.4 in its first turn.
        let provider = Arc::new(Recorder::default());
        let mut h = Harness::new(combined, &project, memory.clone(), provider, None).await?;
        h.run("Review a specific choice").await?;
        ensure!(h.prior_levels(READER).await? == [0.4]);
        h.shutdown(false).await
    }))
    .await
}

/// Every policy and the existing parts of one mode, with another speaker rule.
fn over(original: &ModeProfile, mode: Mode) -> Result<ModeProfile> {
    let voice = Mode::authored("voice")?;
    let mut choices = ModeDeclaration::reference(original.mode);
    choices.mode = voice;
    choices
        .statements
        .retain(|key, _| key.starts_with("facing.") || key.starts_with("expression."));
    Composition {
        members: vec![
            Member {
                mode: original.mode,
                axes: Axis::ALL.to_vec(),
                parts: Some(Parts::Existing),
            },
            Member {
                mode: voice,
                axes: vec![Axis::Facing],
                parts: None,
            },
        ],
        governs: BTreeMap::from([(Axis::Facing, voice)]),
        visibility: BTreeMap::new(),
    }
    .resolve(
        mode,
        &BTreeMap::from([
            (original.mode, Source::Standalone(original)),
            (voice, Source::Partial(&choices)),
        ]),
        config().max_parts,
    )
}

#[tokio::test]
async fn an_existing_public_position_keeps_its_evidence_and_can_speak() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        const PROPOSAL: &str = "leave a reversible migration plan";
        let original = ModeProfile::builtin(Mode::Dialogical);
        let scope = crate::project_scope(&project)?;
        let mut parts = original.roles.seeds();
        let role = original.units.roster.public_origin.as_ref();
        let role = role.context("missing public origin rule")?.role.clone();
        let speakers = [parts[0].id.clone(), parts[1].id.clone()];
        let (id, evidence) = crate::dream::public::formed_position(
            &scope,
            original.mode,
            PROPOSAL,
            [&speakers[0], &speakers[1]],
        )?;
        parts.push(Part {
            id: id.clone(),
            name: "Handover".into(),
            role,
            instruction: "Examine the recurring proposal.".into(),
            active: true,
        });
        let change = crate::engine::UnitChange::from_public(uuid::Uuid::new_v4());
        let keys = kuru_core::StateKeys::for_mode(&scope, original.mode);
        memory
            .put(
                &keys.membership,
                &json!({"record_format":"membership.v1","parts":parts,
                    "relationships":[],"changes":{&id:change}}),
            )
            .await?;
        memory
            .put(
                &crate::engine::received_key(&scope, original.mode, &id)?,
                &evidence,
            )
            .await?;

        let config = capture(&project, EXAMPLE)?;
        let profile = over(&original, config.mode)?;
        let provider = Arc::new(TaggedProvider::default());
        let mut h = Harness::new_with_test_profile(
            config,
            &project,
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        let turn = h.run_for("What would you change?", Some(&id)).await?;
        ensure!(turn.speaker == id);
        ensure!(
            provider
                .requests()
                .iter()
                .filter(|request| request.actor.ends_with(&id))
                .any(|request| {
                    let sent = serde_json::to_string(&request.messages).unwrap();
                    request.instructions.contains(PROPOSAL) || sent.contains(PROPOSAL)
                })
        );
        h.shutdown(false).await
    }))
    .await
}

#[tokio::test]
async fn outside_mail_to_an_existing_part_stays_in_its_own_history() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        use kuru_core::{MailRecipient, OutsideMessage};
        let (combined, standalone) = borrowed(&project)?;
        let (mut h, _) = open(&memory, &project, combined.clone(), None).await?;
        let home = h.checked_namespace(MAKER)?;
        let elsewhere = home.replace("/@workshop/", "/@combined/");
        ensure!(home != elsewhere, "{home}");
        h.shutdown(false).await?;
        let checkout = kuru_memory::project::Project::from_cwd(&project).await?;
        let stop = CancellationToken::new();
        let send = |config: Config, session: Option<String>, delivery: &str| {
            Harness::deliver_outside(
                memory.clone(),
                checkout.clone(),
                config,
                OutsideMessage {
                    recipient: MailRecipient::Identity(MAKER.into()),
                    delivery_id: delivery.into(),
                    session,
                    message: "private delivery".into(),
                },
                "fixture",
                &stop,
            )
        };
        let session = send(combined, None, "first").await?;
        let received = memory.history(&home, 4).await?;
        ensure!(received.len() == 1 && received[0].role == "outside-mcp");
        ensure!(memory.history(&elsewhere, 4).await?.is_empty());

        // The saved conversation is bound to the reviewed member file.
        let before = memory.status().await?.revision;
        let changed = EXAMPLE.replace("Maker", "Designer");
        let (edited, _) = borrowing(&project, &changed)?;
        ensure!(send(edited, Some(session.clone()), "second").await.is_err());
        ensure!(memory.status().await?.revision == before);
        let (restored, _) = borrowed(&project)?;
        ensure!(send(restored, Some(session.clone()), "second").await? == session);
        ensure!(memory.history(&home, 4).await?.len() == 2);
        let (mut single, _) = open(&memory, &project, standalone, None).await?;
        ensure!(single.checked_namespace(MAKER)? == home);
        single.shutdown(false).await
    }))
    .await
}

/// The combined mode, with or without @mirror, and who owns @workshop's parts.
fn workshop_and_mirror(project: &Path, parts: &str, mirror: bool) -> Result<Config> {
    let source = EXAMPLE.split_once("\"facing.eligible\"").unwrap().0;
    let folder = project.join(".kuru/modes");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("mirror.toml"),
        source.replace("workshop", "mirror"),
    )?;
    let second = if mirror {
        "[[composition.members]]\nmode = \"@mirror\"\naxes = [\"roles\"]\nparts = \"existing\"\n"
    } else {
        "[[composition.members]]\nmode = \"ifs\"\naxes = [\"facing\"]\n"
    };
    let governs = if mirror { "roles" } else { "facing" };
    let file = format!(
        "version = 1\nid = \"combined\"\ntitle = \"Changing\"\n\n[[composition.members]]\n\
         mode = \"@workshop\"\n\
         axes = [\"roles\", \"peering\", \"flow\", \"facing\", \"visibility\", \"memory\"]\n\
         parts = \"{parts}\"\n\n{second}\n[composition.governs]\n{governs} = \"@workshop\"\n"
    );
    // Either seed may be retired without losing the workshop's only role.
    let shared_role = source.replace("role = \"reviewer\"", "role = \"builder\"");
    combination(project, &file, &shared_role)
}

#[tokio::test]
async fn a_used_composition_opens_after_its_parts_change_owner_or_a_member_leaves() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        let alliance = kuru_core::RelationshipKind::Alliance;
        let own = workshop_and_mirror(&project, "own", true)?;
        let (mut h, _) = open(&memory, &project, own.clone(), None).await?;
        let inside = h
            .relate(alliance, vec![MAKER.into(), READER.into()])
            .await?;
        let across = h
            .relate(alliance, vec![MAKER.into(), "mirror.reader".into()])
            .await?;
        let notes = h.profile.locations(&h.scope, READER)?.notes;
        memory.append(&notes, "note", "written as own").await?;
        h.archive_unit(READER).await?;
        h.shutdown(false).await?;

        // The same identities now belong to @workshop.
        let existing = workshop_and_mirror(&project, "existing", true)?;
        let (mut h, _) = open(&memory, &project, existing, None).await?;
        ensure!(part(&h, READER)?.active);
        ensure!(h.notes_for(READER, 1).await?.notes.is_empty());
        ensure!(h.topology.relationships.iter().all(|r| r.id != inside.id));
        ensure!(h.topology.relationships.iter().any(|r| r.id == across.id));
        h.archive_unit(MAKER).await?;
        h.shutdown(false).await?;

        // Then @mirror leaves, and with it one end of a link.
        let alone = workshop_and_mirror(&project, "existing", false)?;
        let (mut h, _) = open(&memory, &project, alone, None).await?;
        ensure!(h.topology.relationships.is_empty());
        ensure!(!part(&h, MAKER)?.active);
        h.restore_unit(MAKER).await?;
        h.shutdown(false).await?;

        // The composition can also keep no existing member at all.
        let apart = workshop_and_mirror(&project, "own", false)?;
        let (mut h, _) = open(&memory, &project, apart, None).await?;
        ensure!(h.topology.relationships.iter().all(|r| r.id == inside.id));
        h.shutdown(false).await?;

        // Nothing was lost, so the first file finds everything it had.
        let (mut h, _) = open(&memory, &project, own, None).await?;
        ensure!(!part(&h, READER)?.active && part(&h, MAKER)?.active);
        ensure!(h.notes_for(READER, 1).await?.notes[0].content == "written as own");
        for link in [&inside, &across] {
            ensure!(h.topology.relationships.iter().any(|r| r.id == link.id));
        }
        h.shutdown(false).await
    }))
    .await
}

#[tokio::test]
async fn a_composition_keeps_a_member_part_whose_role_only_that_member_knows() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        // @mirror admits new roles. @workshop governs the pool and does not.
        let combined = paired(&project)?;
        let mirror = project.join(".kuru/modes/mirror.toml");
        let source = fs::read_to_string(&mirror)?;
        fs::write(
            &mirror,
            format!("{source}\"units.roster\" = {{ value = {{ set = \"open\" }} }}\n"),
        )?;
        let workshop = EXAMPLE.split_once("\"facing.eligible\"").unwrap().0;
        let mut alone = capture(
            &project,
            &format!("{workshop}\"roles.required\" = {{ value = [\"builder\"] }}\n"),
        )?;
        let mut combined = Config {
            mode: combined.mode,
            ..alone.clone()
        };
        combined.mode = Mode::authored("combined")?;
        alone.mode = Mode::authored("mirror")?;
        let add = |name: &str| DreamProposal::Add {
            name: name.into(),
            role: "archivist".into(),
            instruction: "Keep the sources in order.".into(),
        };
        let (mut single, _) = open(&memory, &project, alone.clone(), None).await?;
        ensure!(
            single
                .apply_dream(vec![add("Keeper")])
                .await?
                .accepted
                .len()
                == 1
        );
        let keeper = single.resolve("Keeper")?;
        single.shutdown(false).await?;

        let (mut h, _) = open(&memory, &project, combined.clone(), None).await?;
        ensure!(part(&h, &keeper)?.active);
        h.archive_unit(READER).await?;
        h.shutdown(false).await?;
        let (mut single, _) = open(&memory, &project, alone, None).await?;
        ensure!(part(&single, &keeper)?.active);
        // A part with a new role can also arrive after the first adoption.
        single.apply_dream(vec![add("Second keeper")]).await?;
        let second = single.resolve("Second keeper")?;
        single.shutdown(false).await?;
        let (mut h, _) = open(&memory, &project, combined, None).await?;
        ensure!(part(&h, &second)?.active);
        h.shutdown(false).await
    }))
    .await
}

#[tokio::test]
async fn renaming_an_existing_part_lasts_and_can_be_undone() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        // Both members name a part "Reader" with the role "reviewer", so the
        // pool shows each with its member's name in front.
        let combined = paired(&project)?;
        let source = EXAMPLE.split_once("\"facing.eligible\"").unwrap().0;
        let events = r#""roles.required" = { value = ["builder"] }
"units.roster" = { value = { set = "open", events = { promote = [{ action = "revise", id = "workshop.reader", name = "Editor", role = "critic" }] } } }"#;
        fs::write(
            project.join(".kuru/modes/team.toml"),
            format!("{source}{events}\n"),
        )?;
        let reviewed = capture(&project, &format!("{source}{events}\n"))?;
        let combined = Config {
            mode: combined.mode,
            ..reviewed.clone()
        };
        let standalone = Config {
            mode: Mode::authored("workshop")?,
            ..reviewed
        };
        let label = |h: &Harness| -> Result<(String, String)> {
            let part = part(h, READER)?;
            Ok((part.name.clone(), part.role.clone()))
        };
        let pair = |name: &str, role: &str| (name.to_owned(), role.to_owned());

        let (mut h, _) = open(&memory, &project, combined.clone(), None).await?;
        let first = pair("@workshop:Reader", "@workshop:reviewer");
        ensure!(label(&h)? == first);
        h.apply_unit_event("promote").await?;
        let changed = pair("@workshop:Editor", "@workshop:critic");
        ensure!(label(&h)? == changed, "{:?}", label(&h)?);
        h.shutdown(false).await?;

        let (mut single, _) = open(&memory, &project, standalone.clone(), None).await?;
        ensure!(label(&single)? == pair("Editor", "critic"));
        single.shutdown(false).await?;

        let (mut h, _) = open(&memory, &project, combined.clone(), None).await?;
        ensure!(label(&h)? == changed);
        h.undo_unit_event(READER).await?;
        ensure!(label(&h)? == first);
        h.shutdown(false).await?;
        let (mut single, _) = open(&memory, &project, standalone, None).await?;
        ensure!(label(&single)? == pair("Reader", "reviewer"));
        single.shutdown(false).await
    }))
    .await
}

#[tokio::test]
async fn a_change_to_an_existing_part_can_be_undone_from_either_mode() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        let (combined, standalone) = borrowed(&project)?;
        for (changing, undoing) in [(&combined, &standalone), (&standalone, &combined)] {
            let (mut h, _) = open(&memory, &project, changing.clone(), None).await?;
            h.archive_unit(MAKER).await?;
            h.shutdown(false).await?;
            let (mut h, _) = open(&memory, &project, undoing.clone(), None).await?;
            ensure!(!part(&h, MAKER)?.active);
            h.undo_unit_event(MAKER).await?;
            ensure!(part(&h, MAKER)?.active);
            h.shutdown(false).await?;
        }
        Ok(())
    }))
    .await
}

#[tokio::test]
async fn undoing_a_dream_leaves_a_later_dream_of_the_other_mode_alone() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        let (combined, standalone) = borrowed(&project)?;
        let add = |name: &str| DreamProposal::Add {
            name: name.into(),
            role: "builder".into(),
            instruction: "Check one assumption.".into(),
        };
        for (first, second, names) in [
            (&combined, &standalone, ["Earlier", "Later"]),
            (&standalone, &combined, ["Third", "Fourth"]),
        ] {
            let (mut h, _) = open(&memory, &project, first.clone(), None).await?;
            h.apply_dream(vec![add(names[0])]).await?;
            let session = h.session.id.clone();
            let mine = h.resolve(names[0])?;
            h.shutdown(false).await?;

            let (mut h, _) = open(&memory, &project, second.clone(), None).await?;
            h.apply_dream(vec![
                add(names[1]),
                DreamProposal::Retire { id: MAKER.into() },
            ])
            .await?;
            let other = h.resolve(names[1])?;
            h.shutdown(false).await?;

            let (mut h, _) = open(&memory, &project, first.clone(), Some(&session)).await?;
            h.undo_dream().await?;
            ensure!(!part(&h, &mine)?.active, "{} stayed", names[0]);
            ensure!(!part(&h, MAKER)?.active, "a retired part came back");
            // The composition's own addition is not in the member's roster.
            ensure!(part(&h, &other).is_ok_and(|part| part.active) || first == &standalone);
            h.shutdown(false).await?;

            let (mut h, _) = open(&memory, &project, second.clone(), None).await?;
            ensure!(part(&h, &other)?.active && !part(&h, MAKER)?.active);
            h.restore_unit(MAKER).await?;
            h.shutdown(false).await?;
        }
        Ok(())
    }))
    .await
}

#[tokio::test]
async fn revision_commands_find_the_records_of_an_existing_added_part() -> Result<()> {
    kuru_memory::test_support::closing(case(async |memory, project| {
        let (combined, standalone) = borrowed(&project)?;
        let (mut single, _) = open(&memory, &project, standalone.clone(), None).await?;
        let addition = DreamProposal::Add {
            name: "Reviser".into(),
            role: "builder".into(),
            instruction: "Review the phrasing.".into(),
        };
        single.apply_dream(vec![addition]).await?;
        let added = single.resolve("Reviser")?;
        single.shutdown(false).await?;
        let (mut h, _) = open(&memory, &project, combined.clone(), None).await?;
        let before = memory.revision().await?;
        // The new builder can replace Maker. Reader is the last required reviewer.
        h.archive_unit(MAKER).await?;
        let notes = h.profile.locations(&h.scope, &added)?.notes;
        h.shutdown(false).await?;
        memory.append(&notes, "note", "kept by the member").await?;
        let sequence = memory.notes(&notes, 1).await?[0].sequence;
        let after = memory.revision().await?;

        let profile = crate::stored_profile(&memory, &project, &combined).await?;
        ensure!(profile.storage_mode(&added) == standalone.mode);
        ensure!(profile.storage_mode(MAKER) == standalone.mode);
        let record = || kuru_memory::RecordKey::Note { sequence };
        let mode = profile.storage_mode(&added);
        crate::record_origin(&memory, None, mode, &added, record()).await?;
        ensure!(
            crate::record_origin(&memory, None, combined.mode, &added, record())
                .await
                .is_err()
        );
        let changes =
            crate::compare_revisions(&memory, &before, &after, mode, Some(&added), 16).await?;
        ensure!(serde_json::to_string(&changes)?.contains("kept by the member"));
        crate::preview_revert(&memory, &project, &profile, &added, &before).await?;
        Ok(())
    }))
    .await
}
