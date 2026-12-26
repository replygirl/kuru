use super::*;
use crate::ui::{composer, draw, tests::fixture};
use ratatui::{Terminal, backend::TestBackend};

fn press(view: &mut View, code: KeyCode) -> Option<String> {
    view.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn type_text(view: &mut View, text: &str) {
    for ch in text.chars() {
        assert_eq!(press(view, KeyCode::Char(ch)), None);
    }
}

fn supply(view: &mut View, paths: &[&str]) {
    view.accept_names(Some(Finished {
        ignored: false,
        names: Some(
            MentionListing {
                paths: paths.iter().map(|p| p.to_string()).collect(),
                ..Default::default()
            }
            .into(),
        ),
    }));
}

fn snapshot(view: &View, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, view)).unwrap();
    terminal
        .backend()
        .buffer()
        .content
        .chunks(width.into())
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn fuzzy_mentions_rank_basenames_and_edit_just_the_query_between_pastes() {
    let mut view = fixture();
    let before = "a".repeat(600);
    let after = "b".repeat(700);
    view.paste(&before);
    view.paste("  ");
    view.paste(&after);
    press(&mut view, KeyCode::Left);
    press(&mut view, KeyCode::Left);
    type_text(&mut view, "@RV");
    supply(
        &mut view,
        &[
            "a/rainvalley",
            "a/river.rs",
            "b/curves",
            "c/rv.rs",
            "d/rv",
            "e/rav",
            "f/vroom",
        ],
    );
    let picker = view.mentions.as_ref().unwrap();
    let ranked: Vec<_> = (0..picker.count()).filter_map(|i| picker.path(i)).collect();
    // river and rav have equal gaps, so retain sorted path order.
    assert_eq!(
        ranked,
        [
            "d/rv",
            "c/rv.rs",
            "b/curves",
            "a/river.rs",
            "e/rav",
            "a/rainvalley"
        ]
    );
    press(&mut view, KeyCode::PageDown);
    press(&mut view, KeyCode::PageUp);
    press(&mut view, KeyCode::Down);
    press(&mut view, KeyCode::Up);
    press(&mut view, KeyCode::Down);
    assert_eq!(press(&mut view, KeyCode::Tab), None);
    assert_eq!(view.input, format!("{before} c/rv.rs {after}"));
    assert_eq!(&view.input[view.cursor..], format!(" {after}"));
    assert!(view.paste_chips.collapsed_ending_at(before.len()).is_some());
    assert!(
        view.paste_chips
            .collapsed_starting_at(view.cursor + 1)
            .is_some()
    );
    assert!(view.mentions.is_none());
}

#[test]
fn mentions_preserve_literal_text_and_delimit_paths() {
    let mut view = fixture();
    type_text(&mut view, "a@b ");
    assert!(view.mentions.is_none());
    view.paste("@pasted ");
    assert!(view.mentions.is_none());
    type_text(&mut view, "@");
    press(&mut view, KeyCode::Esc);
    assert_eq!(
        press(&mut view, KeyCode::Enter).as_deref(),
        Some("a@b @pasted @")
    );
    for (path, expected) in [
        ("src/", "src/"),
        ("d/with space/", "\"d/with space/\""),
        ("d/名前", "\"d/名前\""),
        ("q\"uote", "\"q\\\"uote\""),
    ] {
        let mut view = fixture();
        type_text(&mut view, "@");
        assert_eq!(press(&mut view, KeyCode::Enter), None);
        supply(&mut view, &[path]);
        assert_eq!(press(&mut view, KeyCode::Enter), None);
        assert_eq!(view.input, expected);
    }
    let mut view = fixture();
    view.busy = true;
    type_text(&mut view, "busy @rs");
    assert_eq!(press(&mut view, KeyCode::Esc), None);
    assert_eq!(view.input, "busy @rs");
    assert_eq!(press(&mut view, KeyCode::Esc).as_deref(), Some("/cancel"));
}

#[test]
fn mention_limit_and_obsolete_scans_never_replace_the_draft() {
    let mut view = fixture();
    view.busy = true;
    view.paste(&"a".repeat(composer::DRAFT_BYTE_LIMIT - 3));
    press(&mut view, KeyCode::Enter);
    type_text(&mut view, "@x");
    press(&mut view, KeyCode::F(10));
    supply(&mut view, &["xxx"]);
    assert_eq!(view.mentions.as_ref().unwrap().status(), "Indexing…");
    press(&mut view, KeyCode::F(10));
    supply(&mut view, &["xxx"]);
    press(&mut view, KeyCode::Tab);
    assert_eq!(view.input, "@x");
    assert_eq!(view.queue.len(), 1);
    assert!(view.notice.as_deref().unwrap().contains("128 KiB"));
    assert!(snapshot(&view, 36, 7).contains("128 KiB"));
    press(&mut view, KeyCode::Backspace);
    press(&mut view, KeyCode::Backspace);
    assert!(view.mentions.is_none());
    supply(&mut view, &["obsolete"]);
    assert!(view.input.is_empty());
}

#[test]
fn mention_frames_keep_draft_and_report_incomplete_results() {
    let mut view = fixture();
    type_text(&mut view, "@a");
    for (w, h) in [(12, 5), (36, 7), (40, 14), (80, 24), (120, 40)] {
        let mut view = view.clone();
        let frame = snapshot(&view, w, h);
        assert!(
            frame.contains("Indexing") && frame.contains("@a"),
            "{frame}"
        );
        view.accept_names(Some(Finished {
            ignored: false,
            names: Some(
                MentionListing {
                    paths: vec!["app/".into(), "main.rs".into()],
                    truncated: true,
                    unreadable: 3,
                    omitted: 2,
                }
                .into(),
            ),
        }));
        let frame = snapshot(&view, w, h);
        assert!(
            frame.contains("Truncated") && frame.contains("› dir") && frame.contains("@a"),
            "{frame}"
        );
        if w >= 80 {
            assert!(
                frame.contains("3 unreadable")
                    && frame.contains("2 omitted")
                    && frame.contains("file main.rs"),
                "{frame}"
            );
        }
        type_text(&mut view, "z");
        let frame = snapshot(&view, w, h);
        assert!(
            frame.contains("No match") && frame.contains("@az"),
            "{frame}"
        );
        press(&mut view, KeyCode::F(10));
        view.accept_names(Some(Finished {
            ignored: true,
            names: None,
        }));
        let frame = snapshot(&view, w, h);
        assert!(frame.contains("Unavailable"), "{frame}");
    }
}

#[tokio::test]
async fn mention_scanner_discards_cancelled_work_and_follows_latest_query() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let tmp = tempfile::tempdir()?;
        std::fs::write(tmp.path().join("example.txt"), b"body")?;
        let host = Arc::new(kuru_connectors::ToolHost::new(
            tmp.path(),
            &kuru_core::Config::default(),
        )?);
        let mut view = fixture();
        let mut scanner = Scanner::new(host.mention_source());
        type_text(&mut view, "@");
        scanner.update(&view);
        press(&mut view, KeyCode::F(10));
        scanner.update(&view);
        type_text(&mut view, "xm");
        let timeout = std::time::Duration::from_secs(10);
        assert!(
            tokio::time::timeout(timeout, scanner.next())
                .await?
                .is_none()
        );
        scanner.update(&view);
        view.accept_names(tokio::time::timeout(timeout, scanner.next()).await?);
        assert_eq!(view.mentions.as_ref().unwrap().path(0), Some("example.txt"));
        press(&mut view, KeyCode::F(10));
        scanner.update(&view);
        tokio::time::timeout(timeout, scanner.finish()).await?;
        Ok(())
    })
    .await
}

#[test]
fn mention_picker_leaves_model_and_effort_targets_to_the_setting() {
    for request in [
        "/model @Reality",
        "/effort @Reality",
        "/mode @workshop",
        "/config set mode @workshop",
        "/config set model @literal",
    ] {
        let mut view = fixture();
        type_text(&mut view, request);
        assert!(view.mentions.is_none());
        assert_eq!(press(&mut view, KeyCode::Enter).as_deref(), Some(request));
    }
}
