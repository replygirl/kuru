//! A real managed project can be opened by launches with different reviewed
//! files. No test here installs a profile directly into the harness.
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
        // A declared seed role is still usable when another role alone
        // is compulsory. Editing the file must not suspend its dream peer.
        let source = format!("{EXAMPLE}\n\"roles.required\" = {{ value = [\"reviewer\"] }}\n");
        let cfg = capture(project.path(), &source)?;
        let (mut a, _) = open(&memory, project.path(), cfg, None).await?;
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
        let cfg = capture(project.path(), &text)?;
        let (mut b, _) = open(&memory, project.path(), cfg, Some(&session)).await?;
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
        memory.close().await
    })
    .await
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
