use super::*;
use crate::ui::{
    KeyAction, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, Picker, TerminalEvent, tests::fixture,
};
use kuru_platform::fs::{NameRetention, Privacy};
use std::fs;

#[test]
fn only_a_direct_idle_press_may_open_an_editor() {
    let mut view = fixture();
    let requested = |event: &TerminalEvent| view.keys.pressed(KeyAction::Editor, event);
    let key = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(requested(&TerminalEvent::Key(key)));
    for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
        assert!(!requested(&TerminalEvent::Key(KeyEvent { kind, ..key })));
    }
    assert!(!requested(&TerminalEvent::Paste("\u{f}".into())));
    assert!(view.idle_composer());
    view.busy = true;
    assert!(!view.idle_composer());
    view.busy = false;
    view.picker = Some(Picker::Models);
    assert!(!view.idle_composer());
    view.picker = None;
    view.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(!view.idle_composer());
}

#[test]
fn import_changes_one_whole_draft_and_undo_restores_selection_and_chips() {
    let mut view = fixture();
    view.insert("first");
    view.paste(&"🙂\n".repeat(250));
    view.move_caret(1, true);
    let original = view.input.clone();
    let projected = view.paste_chips.project(&original, view.cursor);
    let selection = view.draft_selection().unwrap();
    assert!(projected.0.contains("[paste"));
    for result in [
        Err("no editor"),
        Ok(("VISUAL", original.clone())),
        Ok(("VISUAL", "z".repeat(composer::DRAFT_BYTE_LIMIT + 1))),
    ] {
        view.finish_editor(result);
        assert_eq!(view.input, original);
        assert_eq!(view.draft_selection(), Some(selection.clone()));
    }
    view.finish_editor(Ok(("VISUAL", "新しい\ntext\n".into())));
    assert_eq!(view.input, "新しい\ntext\n");
    assert_eq!(view.cursor, view.input.len());
    assert!(view.draft_selection().is_none());
    assert!(view.transcript.is_empty());
    view.key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
    assert_eq!(view.input, original);
    assert_eq!(view.draft_selection(), Some(selection));
    assert_eq!(
        view.paste_chips.project(&view.input, view.cursor),
        projected
    );
}

#[test]
fn argument_parsing_preserves_boundaries_without_a_shell() {
    let editor = Editor::parse(
        "VISUAL",
        OsStr::new(r#""my program" --wait "two words" "$draft & cat""#),
    )
    .unwrap();
    assert_eq!(editor.program, "my program");
    assert_eq!(editor.arguments, ["--wait", "two words", "$draft & cat"]);
    assert!(Editor::parse("EDITOR", OsStr::new("./project-tool")).is_err());
    assert!(Editor::parse("EDITOR", OsStr::new("")).is_err());
    #[cfg(unix)]
    assert!(Editor::parse("EDITOR", OsStr::new("nano 'malformed")).is_err());
}

#[test]
fn private_staging_accepts_a_safe_replacement_and_removes_backup_files() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let base = Directory::open(
        &root.path().canonicalize()?,
        Privacy::Inherited,
        NameRetention::Movable,
    )?;
    let original = "full draft\n猫\n";
    let replacement = "a".repeat(composer::DRAFT_BYTE_LIMIT);
    let saved = staged(&base, original, |path| {
        let directory = Directory::open(path, Privacy::OwnerOnly, NameRetention::Movable).unwrap();
        let name = OsStr::new(DRAFT);
        let file = directory.read(name).unwrap();
        assert_eq!(io::read_to_string(file).unwrap(), original);
        fs::rename(path.join(name), path.join("backup")).unwrap();
        let mut file = directory.create_new(name).unwrap();
        file.write_all(replacement.as_bytes()).unwrap();
        Ok(())
    });
    assert_eq!(saved, Ok(replacement));
    assert!(root.path().read_dir()?.next().is_none());
    for (bytes, expected) in [
        (vec![b'x'; composer::DRAFT_BYTE_LIMIT + 1], LIMIT),
        (vec![0xff], INVALID),
        (vec![0x1b], INVALID),
    ] {
        let saved = staged(&base, original, |path| {
            fs::write(path.join(DRAFT), bytes).unwrap();
            Ok(())
        });
        assert_eq!(saved, Err(expected));
        assert!(root.path().read_dir()?.next().is_none());
    }
    assert_eq!(
        staged(&base, original, |path| {
            fs::remove_file(path.join(DRAFT)).unwrap();
            Ok(())
        }),
        Err(INVALID)
    );
    assert_eq!(
        staged(&base, original, |_| Err("interrupted")),
        Err("interrupted")
    );
    assert!(root.path().read_dir()?.next().is_none());
    Ok(())
}

#[test]
fn a_late_directory_swap_cannot_redirect_draft_import_or_cleanup() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let base = Directory::open(
        &root.path().canonicalize()?,
        Privacy::Inherited,
        NameRetention::Movable,
    )?;
    let mut other = None;
    let moved = root.path().join("moved");
    let result = staged(&base, "original", |path| {
        fs::rename(path, &moved).unwrap();
        let replacement = base
            .create_private_directory(path.file_name().unwrap())
            .unwrap();
        let mut file = replacement.create_new(OsStr::new(DRAFT)).unwrap();
        file.write_all(b"unrelated").unwrap();
        other = Some(path.join(DRAFT));
        Ok(())
    });
    assert_eq!(result, Err("Private draft cleanup unconfirmed"));
    assert_eq!(fs::read_to_string(other.unwrap())?, "unrelated");
    assert_eq!(fs::read_to_string(moved.join(DRAFT))?, "original");
    Ok(())
}
