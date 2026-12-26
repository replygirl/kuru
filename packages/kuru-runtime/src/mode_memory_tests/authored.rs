//! A real managed project can be opened by launches with different reviewed
//! files. No test here installs a profile directly into the harness.
mod composition;

use super::*;
use anyhow::{Context, ensure};
use std::fs;

const EXAMPLE: &str = include_str!("../../../../apps/kuru-docs/public/workshop.toml");
const MAKER: &str = "workshop.maker";
const READER: &str = "workshop.reader";

fn capture(project: &Path, source: &str) -> Result<Config> {
    let folder = project.join(".kuru/modes");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("team.toml"), source)?;
    let snapshot = kuru_core::ConfigSnapshot::parse_with_sources(
        None,
        None,
        project,
        None,
        None,
        None,
        &[],
        Default::default(),
    )?;
    let cfg = snapshot.finalize(&Default::default())?;
    Ok(Config {
        modes: cfg.modes,
        mode: Mode::authored("workshop")?,
        ..config()
    })
}

async fn open(
    memory: &MemoryStore,
    project: &Path,
    config: Config,
    resume: Option<&str>,
) -> Result<(Harness, Arc<TaggedProvider>)> {
    let provider = Arc::new(TaggedProvider::default());
    let harness = Harness::new(config, project, memory.clone(), provider.clone(), resume).await?;
    Ok((harness, provider))
}

fn part<'a>(h: &'a Harness, id: &str) -> Result<&'a Part> {
    h.topology
        .parts
        .iter()
        .find(|p| p.id == id)
        .context("missing retained part")
}

#[tokio::test]
async fn outside_mail_resolves_the_saved_file_mode_before_any_new_delivery() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let directory = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(directory.path()).await;
        let result = Box::pin(check_outside_mail(&memory, directory.path())).await;
        memory.close().await?;
        result
    }))
    .await
}

async fn check_outside_mail(memory: &MemoryStore, path: &Path) -> Result<()> {
    use kuru_core::{MailRecipient, OutsideMessage};

    let project = kuru_memory::project::Project::from_cwd(path).await?;
    let cfg = capture(path, EXAMPLE)?;
    let stop = CancellationToken::new();
    let send = |config: Config, session: Option<String>, delivery: &str| {
        Harness::deliver_outside(
            memory.clone(),
            project.clone(),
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
    let absent = memory.status().await?.revision;
    let refused = send(cfg.clone(), None, "before-open").await.unwrap_err();
    ensure!(refused.to_string().contains("stored definition"));
    ensure!(memory.status().await?.revision == absent);

    let (mut owner, _) = open(memory, path, cfg.clone(), None).await?;
    let recipient = owner.checked_namespace(MAKER)?;
    let peer = owner.checked_namespace(READER)?;
    owner.shutdown(false).await?;
    let session = send(cfg.clone(), None, "first").await?;
    let mut other_default = cfg.clone();
    other_default.mode = Mode::Ifs;
    let retained = Some(session.clone());
    ensure!(send(other_default, retained.clone(), "second").await? == session);
    let rows = memory.history(&recipient, 4).await?;
    ensure!(rows.len() == 2 && rows.iter().all(|row| row.role == "outside-mcp"));
    ensure!(memory.history(&peer, 4).await?.is_empty());
    let before = memory.status().await?.revision;
    let unavailable = send(config(), retained.clone(), "third").await.unwrap_err();
    ensure!(unavailable.to_string().contains("[file.missing]"));
    let stale = capture(path, &EXAMPLE.replace("Maker", "Designer"))?;
    ensure!(send(stale, retained.clone(), "third").await.is_err());
    ensure!(send(config(), retained.clone(), "second").await? == session);
    ensure!(memory.status().await?.revision == before);
    let restored = capture(path, EXAMPLE)?;
    ensure!(send(restored, retained, "third").await? == session);
    ensure!(memory.history(&recipient, 4).await?.len() == 3);
    Ok(())
}

#[tokio::test]
async fn authored_roster_changes_require_reopening_and_keep_stable_private_notes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, options, _data) = open_memory(project.path()).await;
        let edited = Box::pin(edit(&memory, project.path())).await;
        memory.close().await?;
        let (resume, cfg) = edited?;
        let reopened = MemoryStore::open(options).await?;
        let result: Result<()> = async {
            let (mut current, provider) =
                open(&reopened, project.path(), cfg, Some(&resume)).await?;
            ensure!(part(&current, MAKER)?.name == "Designer");
            ensure!(current.notes_for(MAKER, 1).await?.notes[0].content == "maker-only");
            ensure!(current.run("Review this again").await?.speaker == READER);
            ensure!(provider.requests().iter().any(|r| r.actor.ends_with(READER)
                && r.instructions.contains("Trace the user's experience")));
            current.shutdown(false).await?;
            Ok(())
        }
        .await;
        reopened.close().await?;
        result
    })
    .await
}

async fn edit(memory: &MemoryStore, project: &Path) -> Result<(String, Config)> {
    let config = capture(project, EXAMPLE)?;
    let mode = config.mode;
    let (mut old, earlier) = open(memory, project, config, None)
        .await
        .context("initial file-backed project")?;
    let result = old.run("Review this").await?;
    ensure!(result.speaker == READER);
    let before = memory.revision().await?;
    let loc = old.profile.locations(&old.scope, MAKER)?.notes;
    memory.append(&loc, "note", "maker-only").await?;
    let after = memory.revision().await?;
    crate::compare_revisions(memory, &before, &after, mode, Some(MAKER), 16)
        .await
        .context("file-backed history")?;
    let updated = EXAMPLE
        .replace("Maker", "Designer")
        .replace("builder", "creator")
        .replace("Suggest the smallest", "Propose a reversible");
    let cfg = capture(project, &updated)?;
    let (mut now, later) = open(memory, project, cfg.clone(), None)
        .await
        .context("adopt updated file")?;
    ensure!(part(&now, MAKER)?.role == "creator");
    let resume = now.session.id.clone();
    ensure!(now.notes_for(MAKER, 1).await?.notes[0].content == "maker-only");
    now.run("Inspect").await?;
    let request = later
        .requests()
        .into_iter()
        .find(|r| r.actor.ends_with(MAKER))
        .context("maker did not participate")?;
    ensure!(request.instructions.contains("Propose a reversible change"));
    ensure!(
        !earlier
            .requests()
            .iter()
            .any(|r| r.instructions.contains("Propose a reversible"))
    );
    let count = earlier.requests().len();
    let failure = old.run("stale").await.expect_err("stale launch");
    ensure!(
        format!("{failure:#}").contains("stored definition"),
        "{failure:#}"
    );
    ensure!(earlier.requests().len() == count);
    now.shutdown(false).await?;
    old.shutdown(false).await?;
    let trimmed = updated.replacen(
        &updated[updated.find("[[parts]]").unwrap()..updated.rfind("[[parts]]").unwrap()],
        "",
        1,
    );
    let (mut one, _) = open(memory, project, capture(project, &trimmed)?, None).await?;
    ensure!(!part(&one, MAKER)?.active);
    ensure!(one.notes_for(MAKER, 1).await?.notes[0].content == "maker-only");
    one.shutdown(false).await?;
    let (mut both, _) = open(memory, project, capture(project, &updated)?, None).await?;
    ensure!(part(&both, MAKER)?.active);
    both.set_mode(Mode::Ifs).await?;
    both.set_mode(mode).await?;
    ensure!(both.profile.mode == mode);
    both.shutdown(false).await?;
    Ok((resume, cfg))
}

#[tokio::test]
async fn authored_file_edit_respects_dream_standing_and_undo_retains_new_text() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(undo_after_file_edit(&memory, project.path())).await;
        memory.close().await?;
        result
    })
    .await
}

async fn undo_after_file_edit(memory: &MemoryStore, project: &Path) -> Result<()> {
    // A declared seed role is still usable when another role alone
    // is compulsory. Editing the file must not suspend its dream peer.
    let source = format!("{EXAMPLE}\n\"roles.required\" = {{ value = [\"reviewer\"] }}\n");
    let cfg = capture(project, &source)?;
    let (mut a, _) = open(memory, project, cfg, None).await?;
    let report = a
        .apply_dream(vec![
            DreamProposal::Add {
                name: "Reviser".into(),
                role: "builder".into(),
                instruction: "Keep the added voice intact.".into(),
            },
            DreamProposal::Retire { id: MAKER.into() },
        ])
        .await?;
    ensure!(report.accepted.len() == 2, "{report:?}");
    let added = a.resolve("Reviser")?;
    let session = a.session.id.clone();
    a.shutdown(false).await?;
    let text = source
        .replace("Suggest the smallest", "Choose one precise")
        .replace("Maker", "Designer");
    let cfg = capture(project, &text)?;
    let (mut b, _) = open(memory, project, cfg, Some(&session)).await?;
    ensure!(!part(&b, MAKER)?.active);
    ensure!(
        part(&b, &added)?.active
            && part(&b, &added)?
                .instruction
                .contains("Keep the added voice intact.")
    );
    b.undo_dream().await?;
    ensure!(part(&b, MAKER)?.active && !part(&b, &added)?.active);
    ensure!(
        part(&b, MAKER)?.name == "Designer"
            && part(&b, MAKER)?.instruction.contains("Choose one precise")
    );
    b.shutdown(false).await?;
    Ok(())
}

/// Undo restores standing from before the dream. It must not forget which
/// parts the file has supplied or paused since then.
#[tokio::test]
async fn undo_keeps_a_part_that_a_later_file_edit_can_restore() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(undo_between_edits(&memory, project.path())).await;
        memory.close().await?;
        result
    })
    .await
}

async fn undo_between_edits(memory: &MemoryStore, path: &Path) -> Result<()> {
    const TESTER: &str = "workshop.tester";
    let added = EXAMPLE.replace(
        "[statements]",
        "[[parts]]\nid = \"tester\"\nname = \"Tester\"\nrole = \"tester\"\ninstruction = \"Try the idea.\"\n\n[statements]",
    );
    let small = capture(path, EXAMPLE)?;
    let (mut before, _) = open(memory, path, small.clone(), None).await?;
    let report = before
        .apply_dream(vec![DreamProposal::Add {
            name: "Reviser".into(),
            role: "builder".into(),
            instruction: "Offer another draft.".into(),
        }])
        .await?;
    ensure!(report.accepted.len() == 1, "{report:?}");
    let reviser = before.resolve("Reviser")?;
    before.shutdown(false).await?;
    let large = capture(path, &added)?;
    let (mut wide, _) = open(memory, path, large.clone(), None).await?;
    ensure!(part(&wide, TESTER)?.active && part(&wide, &reviser)?.active);
    wide.shutdown(false).await?;
    let (mut narrow, _) = open(memory, path, small, None).await?;
    ensure!(!part(&narrow, TESTER)?.active);
    narrow.undo_dream().await?;
    ensure!(!part(&narrow, &reviser)?.active && !part(&narrow, TESTER)?.active);
    narrow.shutdown(false).await?;
    let (mut again, provider) = open(memory, path, large, None).await?;
    ensure!(part(&again, TESTER)?.active && !part(&again, &reviser)?.active);
    again.run("Check the idea").await?;
    ensure!(
        provider
            .requests()
            .iter()
            .any(|request| request.actor.ends_with(TESTER))
    );
    again.shutdown(false).await?;
    Ok(())
}

/// A file can stop admitting a relationship that people already use. The
/// mode stays usable, and the link comes back with its side and history.
#[tokio::test]
async fn a_withdrawn_relationship_kind_pauses_its_links_until_it_returns() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(withdraw_links(&memory, project.path())).await;
        memory.close().await?;
        result
    })
    .await
}

async fn withdraw_links(memory: &MemoryStore, path: &Path) -> Result<()> {
    let sided = format!(
        "{EXAMPLE}\"peering.relationships\" = {{ json = '{}' }}\n",
        r#"{"protection":{"instruction":"Ask what this protects.","sides":{"first":"protector","others":"stake"}}}"#
    );
    let original = capture(path, &sided)?;
    let (mut h, _) = open(memory, path, original.clone(), None).await?;
    let link = h
        .relate(
            kuru_core::RelationshipKind::Protection,
            vec![READER.into(), MAKER.into()],
        )
        .await?;
    let sides = h.topology.first_members.clone();
    ensure!(sides[&link.id] == READER);
    let session = h.session.id.clone();
    let private = h.checked_namespace(&link.id)?;
    h.shutdown(false).await?;
    memory.append(&private, "note", "link-only").await?;
    let without = format!("{EXAMPLE}\"peering.relationships\" = {{ none = true }}\n");
    let withdrawn = capture(path, &without)?;
    for resume in [None, Some(session.as_str())] {
        let (mut h, _) = open(memory, path, withdrawn.clone(), resume).await?;
        ensure!(h.topology.relationships.is_empty() && h.topology.first_members.is_empty());
        ensure!(h.topology.focus.is_none());
        h.run("Continue without the link").await?;
        // Membership changes made meanwhile keep the paused link too, and
        // the person can still read what it holds.
        if resume.is_none() {
            let report = h
                .apply_dream(vec![DreamProposal::Add {
                    name: "Reviser".into(),
                    role: "builder".into(),
                    instruction: "Offer another draft.".into(),
                }])
                .await?;
            ensure!(report.accepted.len() == 1, "{report:?}");
            h.undo_dream().await?;
        }
        ensure!(h.relationship_activity(&link.id).await.is_ok());
        // The memory store finds the owners of private rows in this list.
        let key = h
            .profile
            .memory
            .state_keys(&h.scope, h.profile.mode)
            .membership;
        let stored = memory.get(&key).await?.context("membership")?;
        ensure!(stored["relationships"][0]["id"] == link.id.as_str());
        ensure!(stored["file"]["paused_ids"] == serde_json::json!([link.id]));
        h.shutdown(false).await?;
    }
    let (mut h, _) = open(memory, path, original, Some(&session)).await?;
    ensure!(h.topology.relationships == [link.clone()] && h.topology.first_members == sides);
    ensure!(h.checked_namespace(&link.id)? == private);
    ensure!(
        memory
            .history(&private, 8)
            .await?
            .iter()
            .any(|row| row.plain_text() == Some("link-only"))
    );
    // The person can address the group again, and turns go on as before.
    h.focus(Some(&link.id)).await?;
    h.focus(None).await?;
    h.run("Continue together").await?;
    h.shutdown(false).await?;
    Ok(())
}

/// A launch keeps the files it reviewed at the start. Once a later launch has
/// adopted an edited file, going back to that mode must not undo the edit.
#[tokio::test]
async fn an_older_launch_cannot_switch_back_over_a_later_definition() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(switch_back(&memory, project.path())).await;
        memory.close().await?;
        result
    })
    .await
}

async fn switch_back(memory: &MemoryStore, path: &Path) -> Result<()> {
    let original = capture(path, EXAMPLE)?;
    let mode = original.mode;
    let (mut old, _) = open(memory, path, original, None).await?;
    let edited = capture(path, &EXAMPLE.replace("Maker", "Designer"))?;
    let (mut now, _) = open(memory, path, edited, None).await?;
    old.set_mode(Mode::Ifs).await?;
    refused(old.set_mode(mode).await)?;
    ensure!(old.profile.mode == Mode::Ifs && old.session.mode == Mode::Ifs);
    old.run("Carry on here").await?;
    kept(memory, &mut now, "Designer").await?;
    old.shutdown(false).await?;
    now.shutdown(false).await
}

/// Resuming is the other way back into a mode that this launch is not using.
#[tokio::test]
async fn an_older_launch_cannot_resume_over_a_later_definition() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(resume_back(&memory, project.path())).await;
        memory.close().await?;
        result
    })
    .await
}

async fn resume_back(memory: &MemoryStore, path: &Path) -> Result<()> {
    let original = capture(path, EXAMPLE)?;
    let (mut first, _) = open(memory, path, original.clone(), None).await?;
    let saved = first.session.id.clone();
    first.shutdown(false).await?;
    let elsewhere = Config {
        mode: Mode::Ifs,
        ..original
    };
    let (mut old, _) = open(memory, path, elsewhere, None).await?;
    let current = old.session.id.clone();
    let edited = capture(path, &EXAMPLE.replace("Maker", "Designer"))?;
    let (mut now, _) = open(memory, path, edited.clone(), None).await?;
    refused(old.resume_session(&saved).await)?;
    ensure!(old.session.id == current && old.profile.mode == Mode::Ifs);
    old.run("Carry on here").await?;
    kept(memory, &mut now, "Designer").await?;
    old.shutdown(false).await?;
    now.shutdown(false).await?;
    // The refusal leaves the saved session to a launch with the edited file.
    let (mut again, _) = open(memory, path, edited, Some(&saved)).await?;
    ensure!(part(&again, MAKER)?.name == "Designer");
    again.shutdown(false).await
}

/// Starting elsewhere does not make a reviewed edit older. It is adopted on
/// the way into its mode, until another launch adopts something else.
#[tokio::test]
async fn a_launch_in_another_mode_adopts_its_edit_once() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(adopt_on_switch(&memory, project.path())).await;
        memory.close().await?;
        result
    })
    .await
}

async fn adopt_on_switch(memory: &MemoryStore, path: &Path) -> Result<()> {
    let original = capture(path, EXAMPLE)?;
    let mode = original.mode;
    let away = |config: &Config| Config {
        mode: Mode::Ifs,
        ..config.clone()
    };
    // Nothing is stored for this mode yet, and the switch creates it.
    let (mut first, _) = open(memory, path, away(&original), None).await?;
    first.set_mode(mode).await?;
    let saved = first.session.id.clone();
    first.shutdown(false).await?;
    let edited = capture(path, &EXAMPLE.replace("Maker", "Designer"))?;
    for resume in [false, true] {
        let (mut back, _) = open(memory, path, original.clone(), None).await?;
        ensure!(part(&back, MAKER)?.name == "Maker");
        back.shutdown(false).await?;
        let (mut launch, _) = open(memory, path, away(&edited), None).await?;
        if resume {
            launch.resume_session(&saved).await?;
        } else {
            launch.set_mode(mode).await?;
        }
        ensure!(part(&launch, MAKER)?.name == "Designer");
        launch.run("Inspect").await?;
        launch.set_mode(Mode::Ifs).await?;
        launch.set_mode(mode).await?;
        launch.set_mode(Mode::Ifs).await?;
        // The earlier text is stored again, now by a later launch. This one
        // saw it at the start, but has replaced it since.
        let (mut later, _) = open(memory, path, original.clone(), None).await?;
        refused(launch.set_mode(mode).await)?;
        kept(memory, &mut later, "Maker").await?;
        launch.shutdown(false).await?;
        later.shutdown(false).await?;
    }
    Ok(())
}

fn refused(result: Result<()>) -> Result<()> {
    let error = result.err().context("an older definition was adopted")?;
    ensure!(error.is::<crate::SupersededDefinition>(), "{error:#}");
    Ok(())
}

/// The stored pool still has the later launch's text, and that launch can run.
async fn kept(memory: &MemoryStore, now: &mut Harness, name: &str) -> Result<()> {
    let stored =
        crate::engine::read_topology_with_profile(memory, &now.scope, &now.profile).await?;
    let maker = stored.parts.iter().find(|p| p.id == MAKER);
    ensure!(
        maker.is_some_and(|p| p.name == name),
        "an older definition replaced the stored one"
    );
    now.run("Inspect").await?;
    Ok(())
}
