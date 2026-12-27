use super::*;
use kuru_connectors::DemoProvider;
use kuru_core::{Config, ModeProfile};
use kuru_memory::MemoryStore;

fn press(panel: &mut Panel, code: KeyCode) -> Option<Request> {
    let command = panel.key(KeyEvent::new(code, KeyModifiers::NONE))?;
    assert_eq!(command, "/memory-history");
    panel.request.take()
}

async fn show(harness: &mut Harness, inspection: Option<Request>) -> Result<Box<Panel>> {
    let outcome = dispatch_controlled(
        harness,
        &[],
        "/memory-history",
        &CancellationToken::new(),
        DispatchReviews {
            inspection,
            ..Default::default()
        },
    )
    .await?;
    let DispatchOutcome::Review(panel) = outcome else {
        anyhow::bail!("history evidence must stay in the private panel")
    };
    Ok(panel)
}

async fn follow(harness: &mut Harness, panel: &mut Panel, code: KeyCode) -> Result<Box<Panel>> {
    let action = press(panel, code).context("no browser action")?;
    show(harness, Some(action)).await
}

#[test]
fn busy_history_keeps_the_draft_and_typed_records_keep_their_kind() {
    let mut view = crate::ui::tests::fixture();
    view.begin_operation();
    view.insert("/memory-history");
    assert!(view.submit_input().is_none());
    assert_eq!(view.input, "/memory-history");
    assert_eq!(view.queue.len(), 0);
    assert!(view.notice.is_some());
    assert!(matches!(
        commands::parse("/memory-history hash")
            .unwrap()
            .while_busy(),
        commands::BusyAction::Queue
    ));
    for (key, name) in [
        (RecordKey::Conversation { sequence: 1 }, "Conversation"),
        (
            RecordKey::ContextSummary {
                summary_id: "key".into(),
            },
            "Compaction",
        ),
        (
            RecordKey::StateReport {
                legacy_owner_sha256: None,
            },
            "State report",
        ),
        (RecordKey::Membership, "Membership"),
        (RecordKey::Relationship, "Relationship"),
        (RecordKey::Development { track: "a".into() }, "Development"),
        (
            RecordKey::LearnedValue {
                parameter: "threshold".into(),
            },
            "Learned threshold",
        ),
        (
            RecordKey::SharedStore {
                name: "a".into(),
                sequence: 1,
            },
            "Store",
        ),
        (RecordKey::DreamReview { sequence: 1 }, "Dream review"),
        (RecordKey::ComposerInput { sequence: 1 }, "Composer entry"),
        (RecordKey::Message { sequence: 1 }, "Message"),
    ] {
        assert!(label(&key).contains(name));
        assert!(!label(&key).contains("Note"));
    }
    let row = producer(
        "Compaction",
        OriginWrite {
            revision: "a".repeat(32),
            writer: None,
            invocation_id: Some("call".into()),
            producer: Producer::Operation {
                session_id: Some("session".into()),
                operation_id: "manual".into(),
            },
        },
    );
    assert!(row.label.contains("operation without a turn"));
    assert!(row.detail.contains("call") && row.detail.contains("manual"));
    assert!(
        excerpt(&NoteExcerpt {
            text: "a\u{1b}".into(),
            truncated: true
        })
        .contains("(excerpt)")
    );
}

#[tokio::test]
async fn browser_preserves_candidate_privacy_and_never_refreshes_a_confirmation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let scope = kuru_runtime::project_scope(project.path())?;
        let options =
            kuru_memory::test_support::warmed_open_options(data.path().to_owned(), scope.clone())
                .await?;
        let memory = {
            let _gate = crate::spawn_gate::spawning().await;
            MemoryStore::open(options).await?
        };
        let result = async {
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Default::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                None,
            )
            .await?;
            let profile = ModeProfile::builtin(Mode::Ifs);
            let location = profile.locations(&scope, &harness.topology.parts[0].id)?;
            memory.append(&location.notes, "note", "former").await?;
            let original = memory.revision().await?;
            let address = memory.notes(&location.notes, 1).await?[0].sequence;
            memory.forget_note(&location.notes, address).await?;
            memory.append(&location.notes, "note", "newer").await?;
            let current = memory.revision().await?;
            let mut list = show(&mut harness, None).await?;
            let first = list
                .rows
                .iter()
                .position(|row| row.detail.contains(&original))
                .context("missing earlier revision")?;
            list.select(first);
            ensure!(press(&mut list, KeyCode::Char(' ')).is_none());
            ensure!(list.context.contains(short(&original)));
            press(&mut list, KeyCode::Home);
            let mut diff = follow(&mut harness, &mut list, KeyCode::Enter).await?;
            ensure!(diff.rows.len() == 2 && diff.rows[0].label.contains("Removed"));
            let mut origin = follow(&mut harness, &mut diff, KeyCode::Enter).await?;
            ensure!(origin.rows[0].detail.contains(&original));
            ensure!(origin.rows[0].label.contains("unknown"));
            let mut returned = follow(&mut harness, &mut origin, KeyCode::Left).await?;
            ensure!(returned.rows[0].label == diff.rows[0].label);
            let mut preview = follow(&mut harness, &mut returned, KeyCode::Char('r')).await?;
            ensure!(preview.rows[0].label.contains("Stay forgotten"));
            ensure!(
                press(&mut preview, KeyCode::Enter).is_none()
                    && preview.notice.contains("No changes")
            );
            press(&mut preview, KeyCode::Char(' '));
            ensure!(preview.rows[0].label.contains("Restore forgotten"));
            ensure!(press(&mut preview, KeyCode::F(2)).is_none());
            press(&mut preview, KeyCode::Enter);
            let mut repeat = KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE);
            repeat.kind = KeyEventKind::Repeat;
            ensure!(preview.key(repeat).is_none());
            ensure!(press(&mut preview, KeyCode::Up).is_none());
            check_confirmation_frames(&preview);
            let apply = press(&mut preview, KeyCode::F(2)).context("confirmation missing")?;
            ensure!(memory.revision().await? == current);
            memory
                .append(&location.history, "assistant", "PRIVATE later conversation")
                .await?;
            let moved = memory.revision().await?;
            let denied = show(&mut harness, Some(apply)).await?;
            ensure!(denied.notice.contains("stale"));
            ensure!(
                follow(&mut harness, &mut diff, KeyCode::Char('r'))
                    .await?
                    .notice
                    .contains("stale")
            );
            ensure!(
                memory.revision().await? == moved
                    && memory.notes(&location.notes, 2).await?.len() == 1
            );
            Box::pin(candidate(&mut harness, &memory, &location.notes)).await?;
            harness.shutdown(false).await
        }
        .await;
        memory.close().await?;
        result
    })
    .await
}

fn check_confirmation_frames(preview: &Panel) {
    let mut view = crate::ui::tests::fixture();
    view.insert("unsent draft");
    view.review = Some(Box::new(preview.clone()));
    for (width, height) in [(60, 15), (80, 24), (120, 36)] {
        let frame = super::super::tests::frame(&mut view, width, height);
        assert!(
            frame.contains("F2 confirm") && frame.contains("Esc cancel"),
            "{frame}"
        );
        assert!(!frame.contains("unsent draft"));
    }
    for _ in 0..2 {
        view.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    }
    assert!(view.review.is_none());
    assert_eq!(view.input, "unsent draft");
}

async fn candidate(harness: &mut Harness, memory: &MemoryStore, notes: &str) -> Result<()> {
    let retained = memory.begin_candidate("staged").await?;
    retained
        .view()
        .append(notes, "dream", "PRIVATE proposed text")
        .await?;
    let main = memory.revision().await?;
    let mut list = show(harness, None).await?;
    let mut candidates = follow(harness, &mut list, KeyCode::Tab).await?;
    ensure!(candidates.rows[0].detail.contains(retained.branch()));
    let mut diff = follow(harness, &mut candidates, KeyCode::Enter).await?;
    ensure!(diff.notice.contains("Read-only") && !format!("{diff:?}").contains("PRIVATE"));
    ensure!(press(&mut diff, KeyCode::Char('r')).is_none());
    let mut origin = follow(harness, &mut diff, KeyCode::Enter).await?;
    ensure!(origin.rows[0].label.contains("unknown"));
    ensure!(press(&mut origin, KeyCode::Char('r')).is_none());
    retained
        .view()
        .append(notes, "dream", "PRIVATE newer proposal")
        .await?;
    let mut stale = follow(harness, &mut candidates, KeyCode::Enter).await?;
    ensure!(stale.title == "Revision unavailable" && stale.notice.contains("candidate"));
    ensure!(follow(harness, &mut stale, KeyCode::Left).await?.title == "Memory revisions");
    let bad = Request::Versions(Box::new(Action(Open::List(List {
        candidates: true,
        after: Some("bad\0cursor".into()),
        pinned: None,
    }))));
    ensure!(show(harness, Some(bad)).await?.title == "Revision unavailable");
    ensure!(memory.revision().await? == main);
    retained.abandon().await
}
