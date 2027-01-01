use super::*;
use crate::ui::{InstructionPrompt, PermissionDisplay, PermissionPrompt, Picker, tests::fixture};
use std::collections::HashSet;

fn press(chord: Chord) -> KeyEvent {
    KeyEvent::new(chord.0, chord.1)
}

#[test]
fn held_shift_preserves_edits_and_explicit_bindings_win() -> anyhow::Result<()> {
    let mut keys = Keys::default();
    for (context, action) in [
        (Context::Edit, Action::Erase),
        (Context::Picker, Action::PickerErase),
        (Context::Question, Action::QuestionErase),
        (Context::Attachments, Action::ImageErase),
        (Context::Search, Action::SearchErase),
        (Context::Recall, Action::RecallErase),
        (Context::NoteEditField, Action::NoteErase),
    ] {
        assert_eq!(keys.lookup(context, press(shift(plain(Backspace)))), action);
    }
    for (context, chord, expected) in [
        (Context::Edit, plain(Delete), Action::DeleteNext),
        (Context::NoteEditField, plain(Delete), Action::NoteDelete),
        (Context::Edit, ctrl(Backspace), Action::EraseWord),
        (Context::Edit, alt(Delete), Action::DeleteWord),
    ] {
        assert_eq!(keys.lookup(context, press(shift(chord))), expected);
    }
    assert_eq!(
        keys.lookup(Context::Composer, press(ctrl(Enter))),
        Action::Send
    );
    keys.configure("edit.delete = ['Shift+Backspace']")?;
    assert_eq!(
        keys.lookup(Context::Edit, press(shift(plain(Backspace)))),
        Action::DeleteNext
    );
    Ok(())
}

#[test]
fn unavailable_alt_actions_never_type_into_the_draft() -> anyhow::Result<()> {
    let mut view = fixture();
    view.keys
        .configure("composer.parts = ['Alt+X']\ncomposer.queue = ['Alt+M']")?;
    view.paste("keep this");
    view.busy = true;
    assert!(view.key(press(alt(Char('x')))).is_none());
    view.busy = false;
    assert!(view.key(press(alt(Char('m')))).is_none());
    assert_eq!(view.input, "keep this");
    view.key(press(shift(plain(Backspace))));
    assert_eq!(view.input, "keep thi");
    Ok(())
}

#[cfg(unix)]
#[test]
fn linked_personal_directory_keeps_the_checked_file_boundary() -> anyhow::Result<()> {
    use kuru_platform::fs::{Directory, DirectoryExclusion};
    use std::{fs, os::unix::fs::symlink};
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let workspace = Directory::ensure_private(&root.join("workspace"))?;
    let data = Arc::new(DirectoryExclusion::new(&root.join("data"))?);
    let actual = root.join("personal");
    fs::create_dir(&actual)?;
    let alias = root.join("alias");
    symlink(&actual, &alias)?;
    let load = |path| Keys::load(Some(path), &workspace, data.clone());
    let keys = load(alias.clone())?;
    assert!(keys.help().contains("built-in defaults"));
    let file = actual.join("keybindings.toml");
    assert!(!file.exists());
    keys.edit_file(&workspace, |dir, name| fs::write(dir.join(name), EXAMPLE))??;
    assert_eq!(load(alias.clone())?.hint(Action::Deny, "4"), "0");
    let original = actual.join("original");
    fs::rename(&file, &original)?;
    symlink(&original, &file)?;
    assert!(load(alias).is_err());
    for (label, path) in [
        ("state", data.path().to_owned()),
        ("repository", workspace.path().join(".kuru")),
    ] {
        fs::create_dir_all(&path)?;
        fs::write(path.join("keybindings.toml"), EXAMPLE)?;
        let alias = root.join(label);
        symlink(path, &alias)?;
        assert!(load(alias).is_err());
    }
    Ok(())
}

#[test]
fn named_defaults_are_unique_and_round_trip_in_each_screen() {
    let keys = Keys::default();
    let help = keys.help();
    let mut contexts = HashSet::new();
    let mut entries = 0;
    for &context in Context::ALL {
        assert!(contexts.insert(context.name()));
        let row = help
            .lines()
            .find(|line| line.starts_with(&format!("[{}]", context.name())))
            .unwrap();
        let mut names = HashSet::new();
        let mut chords = HashSet::new();
        for &action in context.actions() {
            let name = BINDINGS[action as usize].name;
            assert!(names.insert(name));
            assert!(!keys.chords(action).is_empty());
            entries += 1;
            let printed = keys
                .chords(action)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("/");
            assert!(row.contains(&format!("{name}={printed}")), "{row}");
            for &chord in keys.chords(action) {
                assert!(chords.insert(chord), "{context:?} {chord}");
                assert_eq!(keys.lookup(context, press(chord)), action);
                let release = KeyEvent {
                    kind: KeyEventKind::Release,
                    ..press(chord)
                };
                assert_eq!(keys.lookup(context, release), Action::Unbound);
                if context != Context::Global {
                    assert_eq!(keys.lookup(Context::Global, press(chord)), Action::Unbound);
                }
            }
        }
    }
    assert_eq!(entries, BINDINGS.len());
    assert_eq!(
        keys.lookup(Context::Palette, press(plain(BackTab))),
        Action::FillReverse
    );
    assert_eq!(
        keys.lookup(Context::Composer, press(shift(ctrl(Char('Z'))))),
        Action::Redo
    );
    assert!(keys.matches(Action::Copy, press(alt(Char('Y')))));
    assert!(keys.matches(Action::Interrupt, press(ctrl(Char('C')))));
    assert!(help.contains("send=Enter · newline=Alt+Enter/Shift+Enter"));
    assert!(help.contains("[approval] once=1/Alt+1"));
    assert!(help.contains("built-in defaults"));
}

#[test]
fn widget_dispatch_preserves_repeats_and_never_exposes_an_unowned_action() {
    let keys = Keys::default();
    let review = [Context::Review, Context::Dreams];
    for chord in [plain(F(2)), plain(Esc), plain(Char('n'))] {
        for kind in [KeyEventKind::Press, KeyEventKind::Repeat] {
            let key = KeyEvent {
                kind,
                ..press(chord)
            };
            assert_eq!(keys.widget(&review, key), Some(key));
        }
        let release = KeyEvent {
            kind: KeyEventKind::Release,
            ..press(chord)
        };
        assert_eq!(keys.widget(&review, release), None);
    }
    assert_eq!(keys.widget(&review, press(alt(Esc))), None);
    assert_eq!(keys.widget(&review, press(plain(F(5)))), None);
    let alternate = KeyEvent {
        kind: KeyEventKind::Repeat,
        ..press(plain(F(5)))
    };
    assert_eq!(
        keys.widget(&[Context::Grants], alternate),
        Some(KeyEvent {
            code: Esc,
            ..alternate
        })
    );
}

#[test]
fn overlapping_keys_move_between_the_picker_recall_and_composer() {
    let mut view = fixture();
    view.paste("waiting");
    let history = press(ctrl(Char('r')));
    let esc = press(plain(Esc));
    view.open_picker(Picker::Sessions);
    assert_eq!(view.key(history), None);
    assert!(view.recall.is_none());
    view.key(esc);
    assert!(view.picker.is_none());
    view.key(history);
    assert!(view.recall.is_some());
    view.key(esc);
    assert_eq!(view.input, "waiting");
    view.key(press(shift(plain(Left))));
    view.key(press(plain(Backspace)));
    assert_eq!(view.input, "waitin");
    view.key(press(ctrl(Char('z'))));
    assert_eq!(view.input, "waiting");
    assert_eq!(view.key(press(ctrl(Char('c')))).as_deref(), Some("/quit"));
}

#[test]
fn review_answers_require_an_exact_press_and_cancellation_never_grants() {
    let mut view = fixture();
    view.busy = true;
    view.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "write".into(),
            scope: "project file sample".into(),
            preview: "review".into(),
            rememberable: true,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    });
    for instruction in [false, true] {
        if instruction {
            view.permission_prompt = None;
            view.instruction_prompt = Some(InstructionPrompt {
                display: "workspace".into(),
                persistent_allowed: true,
                scroll: 0,
            });
        }
        let once = press(alt(Char('1')));
        for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
            assert_eq!(view.key(KeyEvent { kind, ..once }), None);
        }
        assert_eq!(view.key(press(shift(alt(Char('1'))))), None);
        assert_eq!(
            view.terminal_event(TerminalEvent::Paste("1\n".into())).1,
            None
        );
        assert_eq!(view.key(press(ctrl(Char('c')))).as_deref(), Some("/cancel"));
        let expected = if instruction {
            "/instruction-once"
        } else {
            "/approval-once"
        };
        assert_eq!(view.key(once).as_deref(), Some(expected));
    }
}

const EXAMPLE: &str = include_str!("../../../../kuru-docs/public/keybindings.toml");

#[test]
fn permission_review_follows_custom_keys_and_requires_a_visible_warning() -> anyhow::Result<()> {
    use crate::ui::automatic::Tab;
    use kuru_connectors::permissions::review::ReviewSession;

    let mut v = fixture();
    v.permission_rows = Some(vec![]);
    v.automatic.session = Some(ReviewSession::new(Default::default())?);
    v.keys
        .configure("grants.tab=['F6']\ngrants.apply=['F7']\ngrants.confirm=['F8']")?;
    assert!(paint(&mut v, 80, 24).contains("F6 switch"));
    v.key(press(plain(Tab)));
    assert_eq!(v.automatic.tab, Tab::Grants);
    v.key(press(plain(F(6))));
    assert!(paint(&mut v, 80, 24).contains("F7 change"));
    assert_eq!(v.key(press(plain(Enter))), None);
    assert_eq!(
        v.key(press(plain(F(7)))).as_deref(),
        Some("/permissions explicit")
    );
    v.automatic.index = 3;
    assert_eq!(v.key(press(plain(F(7)))), None);
    let confirm = || TerminalEvent::Key(press(plain(F(8))));
    assert_eq!(v.terminal_event(confirm()).1, None);
    paint(&mut v, 30, 9);
    assert_eq!(v.terminal_event(confirm()).1, None);
    let screen = paint(&mut v, 80, 24);
    assert!(
        screen.contains("F8 confirm") && screen.contains("unrestricted"),
        "{screen}"
    );
    assert_eq!(
        v.terminal_event(TerminalEvent::Key(press(plain(F(2))))).1,
        None
    );
    assert_eq!(
        v.terminal_event(confirm()).1.as_deref(),
        Some("/permissions confirm")
    );
    Ok(())
}

#[test]
fn schema_example_and_written_defaults_match_the_action_inventory() -> anyhow::Result<()> {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../kuru-docs/public/keybindings.v1.schema.json"
    ))?;
    let validator = jsonschema::validator_for(&schema)?;
    let template = Keys::template();
    let defaults = toml::from_str::<toml::Table>(&template)?;
    let sections = schema["properties"].as_object().unwrap();
    assert_eq!(sections.len(), Context::ALL.len());
    assert!(validator.is_valid(&serde_json::to_value(&defaults)?));
    let mut keys = Keys::default();
    keys.configure(&template)?;
    for &context in Context::ALL {
        let name = context.name();
        let fields = &sections[name]["propertyNames"]["enum"];
        assert_eq!(fields.as_array().unwrap().len(), context.actions().len());
        assert_eq!(
            defaults[name].as_table().unwrap().len(),
            context.actions().len()
        );
        assert!(!keys.changed(context));
    }
    assert!(
        validator.is_valid(&serde_json::to_value(toml::from_str::<toml::Table>(
            EXAMPLE
        )?)?)
    );
    keys.configure(EXAMPLE)?;
    assert_eq!(keys.hint(Action::Send, "↵"), "Ctrl+T");
    assert_eq!(keys.hint(Action::Model, "F2"), "Ctrl+L");
    assert_eq!(keys.hint(Action::Effort, "F3"), "F3");
    assert_eq!(keys.alternatives(Action::ApproveOnce, "1"), "7/Alt+7");
    assert!(keys.changed(Context::Approval));
    assert!(keys.help().contains("deny=0/Alt+0"));
    for invalid in [
        serde_json::json!({"composer":{"send":"Enter"}}),
        serde_json::json!({"approval":{"deny":[]}}),
        serde_json::json!({"unknown":{}}),
        serde_json::json!({"composer":{"other":["Esc"]}}),
        serde_json::json!({"edit":{"up":["North"]}}),
    ] {
        assert!(!validator.is_valid(&invalid));
    }
    Ok(())
}

#[test]
fn invalid_or_conflicting_keys_leave_the_original_mapping_intact() {
    let mut keys = Keys::default();
    keys.configure(EXAMPLE).unwrap();
    for (doc, name) in [
        ("unknown.send=['Ctrl+T']", "unknown"),
        ("composer.outside=['Ctrl+T']", "composer.outside"),
        (
            "composer.\"outside\\u001B\"=['Ctrl+T']",
            "composer.outside\\u{1b}",
        ),
        ("edit='Left'", "edit"),
        ("composer.send='Ctrl+T'", "composer.send"),
        ("composer.send=[1]", "composer.send"),
        ("composer.send=['Ctrl++']", "composer.send"),
        ("composer.send=['Ctrl+Ctrl+Y']", "duplicate modifier"),
        ("composer.send=['Tab','tab']", "duplicate shortcut"),
        (
            "composer.send=['BackTab','Shift+Tab']",
            "duplicate shortcut",
        ),
        ("approval.once=['Ctrl+I']", "Ctrl+I"),
        ("composer.send=['Ctrl+M']", "Ctrl+M"),
        ("composer.send=['s']", "typing"),
        ("composer.send=['F0']", "unknown key"),
        ("composer.send=['F13']", "unknown key"),
        (
            "composer.send=['Enter','Alt+T','Ctrl+T','F2','F3']",
            "one to four",
        ),
        ("approval.deny=[]", "approval.deny"),
        ("approval.once=['4']", "approval.deny"),
        ("global.interrupt=['F10']", "reserved"),
        ("global.interrupt=['Ctrl+C','F10']", "reserved"),
        ("approval.deny=['Ctrl+C']", "global.interrupt"),
        ("composer.send=['Ctrl+F']", "navigation.find"),
        (
            "edit.up=['Ctrl+T']\nnavigation.model=['ctrl+t']",
            "navigation.model",
        ),
        ("composer.parts=['Alt+V']", "composer.dictate"),
        ("palette.fill=['Ctrl+P']", "composer.parts"),
        ("note_edit.clear=['F2']", "note.confirm"),
        ("note.close=['g']", "note.close"),
        ("dreams.accept=['F2']", "review.confirm"),
        ("selection.copy=['Alt+Y']", "composer.copy"),
        ("search.close=['Ctrl+F']", "navigation.find"),
        ("question.submit=['Enter']", "confirmation"),
        ("attachments.clipboard=['Enter']", "confirmation"),
        ("composer.send=[", "line 1"),
    ] {
        let error = keys.configure(doc).unwrap_err();
        assert!(format!("{error:#}").contains(name), "{doc}: {error:#}");
        assert_eq!(keys.hint(Action::Send, "↵"), "Ctrl+T");
    }
    #[cfg(windows)]
    for doc in ["composer.queue=['Enter']", "attachments.file=['Enter']"] {
        assert!(keys.configure(doc).is_err());
    }
}

#[test]
fn only_checked_personal_bindings_are_accepted_once() -> anyhow::Result<()> {
    use kuru_platform::fs::{Directory, DirectoryExclusion};
    use std::fs;
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().canonicalize()?;
    let project = Directory::ensure_private(&base.join("project"))?;
    let data = Arc::new(DirectoryExclusion::new(&base.join("data"))?);
    let home = base.join("config").join("kuru");
    let path = home.join("keybindings.toml");
    let load = |dir| Keys::load(dir, &project, data.clone());
    assert!(load(None)?.help().contains("built-in defaults"));
    assert!(
        load(Some(home.clone()))?
            .help()
            .contains("built-in defaults")
    );
    assert!(!home.exists());
    fs::create_dir_all(&home)?;
    assert!(
        load(Some(home.clone()))?
            .help()
            .contains("built-in defaults")
    );
    for denied in [data.path(), project.path()] {
        let dir = denied.join(".kuru");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("keybindings.toml"), EXAMPLE)?;
        let error = load(Some(dir)).unwrap_err();
        assert!(format!("{error:#}").contains("keybindings.toml"));
    }
    fs::write(&path, EXAMPLE)?;
    let captured = load(Some(home.clone()))?;
    assert!(captured.origin().contains("keybindings.toml"));
    fs::write(&path, "approval.deny = []")?;
    assert_eq!(captured.hint(Action::Deny, "4"), "0");
    let error = load(Some(home.clone())).unwrap_err();
    assert!(format!("{error:#}").contains("approval.deny"));
    fs::write(&path, vec![b' '; 65_537])?;
    assert!(format!("{:#}", load(Some(home.clone())).unwrap_err()).contains("64 KiB"));
    fs::write(&path, [0xff])?;
    assert!(format!("{:#}", load(Some(home.clone())).unwrap_err()).contains("UTF-8"));
    fs::write(&path, EXAMPLE)?;
    fs::hard_link(&path, project.path().join("redirect"))?;
    assert!(load(Some(home)).is_err());
    Ok(())
}

#[test]
fn explicit_editor_creates_once_and_never_changes_the_current_snapshot() -> anyhow::Result<()> {
    use kuru_platform::fs::{Directory, DirectoryExclusion};
    use std::fs;
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().canonicalize()?;
    let project = Directory::ensure_private(&base.join("project"))?;
    let data = Arc::new(DirectoryExclusion::new(&base.join("data"))?);
    let home = base.join("config").join("kuru");
    let path = home.join("keybindings.toml");
    let load = |dir| Keys::load(dir, &project, data.clone());
    let keys = load(Some(home.clone()))?;
    assert!(!home.exists());
    keys.edit_file(&project, |dir, name| {
        assert_eq!(dir.join(name), path);
        assert_eq!(fs::read_to_string(&path)?, Keys::template());
        fs::write(&path, EXAMPLE)
    })??;
    assert_eq!(keys.hint(Action::Send, "Enter"), "Enter");
    assert_eq!(load(Some(home))?.hint(Action::Send, "Enter"), "Ctrl+T");
    keys.edit_file(&project, |_, _| {
        assert_eq!(fs::read_to_string(&path).unwrap(), EXAMPLE)
    })?;
    let refuse = |keys: Keys| {
        assert!(
            keys.edit_file(&project, |_, _| panic!("opened an unsafe file"))
                .is_err()
        )
    };
    refuse(load(None)?);
    let inside = project.path().join(".config/kuru");
    let from_home = load(Some(inside.clone()))?;
    from_home.edit_file(&project, |dir, name| fs::write(dir.join(name), EXAMPLE))??;
    assert_eq!(load(Some(inside))?.hint(Action::Send, "Enter"), "Ctrl+T");
    for denied in [data.path(), project.path()] {
        let dir = denied.join(".kuru/new");
        refuse(load(Some(dir.clone()))?);
        assert!(!dir.exists());
    }
    fs::hard_link(&path, project.path().join("redirect"))?;
    refuse(keys);
    Ok(())
}

#[test]
fn named_help_and_command_completion_follow_the_current_personal_source() -> anyhow::Result<()> {
    let mut view = fixture();
    let text = EXAMPLE.replace("[navigation]", "[navigation]\ntheme=['Alt+G']");
    let text = text.replace("[composer]", "[composer]\nparts=['Alt+X']\nnotes=['Alt+U']");
    view.keys.configure(&text)?;
    let help = view.command_registry.help_text(&view.keys);
    for label in [
        "Ctrl+T send",
        "Ctrl+L models",
        "7/Alt+7 Once",
        "0/Alt+0 Deny",
        "Alt+X",
        "Alt+U",
        "/keybindings",
    ] {
        assert!(help.contains(label), "{label} missing from {help}");
    }
    for stale in [
        "Enter send",
        "F2 models",
        "1/Alt+1 Once",
        "4/Alt+4 Deny",
        "Ctrl+P",
        "Ctrl+N",
        "F1 toggles",
    ] {
        assert!(!help.contains(stale), "{stale} still in {help}");
    }
    assert!(help.contains("(Alt+G)") && !help.contains("(F1)"));
    let choices = view.command_registry.suggestions("/parts", &view.keys);
    assert!(choices[0].summary.contains("Alt+X"));
    let screen = paint(&mut view, 128, 40);
    assert!(
        screen.contains("Ctrl+T send") && !screen.contains("↵ send"),
        "{screen}"
    );
    Ok(())
}

#[test]
fn personal_actions_move_without_changing_input_authority() -> anyhow::Result<()> {
    let mut view = fixture();
    view.keys.configure(&format!(
        r#"{EXAMPLE}
[palette]
accept = ["Alt+T"]
[edit]
left = ["Alt+L"]
[picker]
cancel = ["Ctrl+T"]
[review]
confirm = ["F1"]
[question]
submit = ["Alt+V"]"#
    ))?;
    let send = press(ctrl(Char('t')));
    view.paste("ab");
    assert!(view.key(press(plain(Left))).is_none());
    assert_eq!(view.cursor, 2);
    view.key(press(alt(Char('l'))));
    assert_eq!(view.cursor, 1);
    assert!(view.key(press(plain(Enter))).is_none());
    assert_eq!(view.key(send).as_deref(), Some("ab"));
    view.key(press(plain(F(2))));
    assert!(view.picker.is_none());
    view.key(press(ctrl(Char('l'))));
    assert_eq!(view.picker, Some(Picker::Models));
    view.key(press(plain(Esc)));
    assert!(view.picker.is_some());
    assert!(view.key(send).is_none());
    assert!(view.picker.is_none());
    view.paste("/cop");
    let accept = press(alt(Char('t')));
    assert_eq!(view.key(press(plain(Enter))), None);
    assert_eq!(view.input, "/cop");
    assert_eq!(view.key(accept), None);
    assert_eq!(view.input, "/copy");
    assert_eq!(view.key(accept).as_deref(), Some("/copy"));
    assert_eq!(
        view.keys.widget(&[Context::Review], press(plain(F(2)))),
        None
    );
    assert_eq!(
        view.keys.widget(&[Context::Review], press(plain(F(1)))),
        Some(press(plain(F(2))))
    );
    assert!(
        view.keys
            .pressed(Action::Answer, &TerminalEvent::Key(press(alt(Char('v')))))
    );
    assert!(
        !view
            .keys
            .pressed(Action::Answer, &TerminalEvent::Key(press(plain(F(9)))))
    );
    assert_eq!(view.key(press(ctrl(Char('c')))).as_deref(), Some("/quit"));
    view.busy = true;
    assert_eq!(view.key(press(ctrl(Char('c')))).as_deref(), Some("/cancel"));
    Ok(())
}

fn paint(view: &mut crate::ui::View, width: u16, height: u16) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut targets = Default::default();
    terminal
        .draw(|frame| crate::ui::render::draw_with_targets(frame, view, &mut targets))
        .unwrap();
    view.targets = targets;
    terminal
        .backend()
        .buffer()
        .content
        .chunks(usize::from(width))
        .map(|line| line.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn argument_hint_tracks_the_action_that_handles_the_draft() -> anyhow::Result<()> {
    let mut view = fixture();
    view.keys
        .configure("composer.send=['Ctrl+T']\npalette.accept=['Alt+T']")?;
    let accept = press(alt(Char('t')));
    let send = press(ctrl(Char('t')));
    view.paste("/mode dia");
    let screen = paint(&mut view, 80, 24);
    assert!(screen.contains("Ctrl+T run as typed"), "{screen}");
    assert!(!screen.contains("Alt+T accept"), "{screen}");
    assert!(view.key(accept).is_none());
    assert_eq!(view.input, "/mode dia");

    view.key(press(plain(Down)));
    let screen = paint(&mut view, 80, 24);
    assert!(screen.contains("Alt+T accept"), "{screen}");
    assert!(view.key(accept).is_none());
    assert_eq!(view.input, "/mode dialogical");

    view.key(press(plain(Tab)));
    let screen = paint(&mut view, 80, 24);
    assert!(screen.contains("Ctrl+T run as typed"), "{screen}");
    assert_eq!(view.key(send).as_deref(), Some("/mode dialogical"));
    Ok(())
}

#[test]
fn a_blocked_clipboard_uses_the_persons_actual_mouse_release_action() -> anyhow::Result<()> {
    let mut view = fixture();
    view.keys.configure("global.mouse=['Alt+W']")?;
    let mut bytes = Vec::new();
    view.request_copy(&mut bytes, false);
    assert_eq!(
        view.notice.as_deref(),
        Some("Clipboard unsupported · use Alt+W or /export PATH")
    );
    assert!(bytes.is_empty());
    Ok(())
}

#[test]
fn a_note_change_requires_the_entire_current_confirmation_legend() -> anyhow::Result<()> {
    let mut view = fixture();
    view.keys
        .configure("note.confirm=['F1','Alt+V']\nnote.forget=['g']")?;
    view.notes = Some(Box::new(crate::ui::notes::Panel::new(
        kuru_runtime::NotesView {
            mode: kuru_core::Mode::Ifs,
            identity: "witness".into(),
            requested_limit: 100,
            truncated: false,
            notes: vec![kuru_memory::StoredNote {
                sequence: 1,
                role: "transfer".into(),
                content: "Quote".into(),
                origin: None,
                derived: None,
            }],
        },
    )));
    let trigger =
        |view: &mut crate::ui::View, chord| view.terminal_event(TerminalEvent::Key(press(chord))).1;
    trigger(&mut view, plain(Char('e')));
    assert!(paint(&mut view, 80, 24).contains("Use g to forget"));
    trigger(&mut view, plain(Char('g')));
    assert!(trigger(&mut view, plain(F(1))).is_none());
    paint(&mut view, 12, 7);
    assert!(trigger(&mut view, alt(Char('v'))).is_none());
    let screen = paint(&mut view, 80, 24);
    assert!(screen.contains("F1/Alt+V forget"), "{screen}");
    assert!(trigger(&mut view, plain(F(2))).is_none());
    assert_eq!(
        trigger(&mut view, alt(Char('v'))).as_deref(),
        Some("/notes witness")
    );
    trigger(&mut view, plain(Esc));
    trigger(&mut view, plain(Char('g')));
    assert!(trigger(&mut view, plain(F(1))).is_none());
    Ok(())
}

#[test]
fn a_hidden_or_stale_gesture_never_decides_a_new_question() -> anyhow::Result<()> {
    let mut view = fixture();
    view.busy = true;
    view.keys.configure(&format!(
        "{EXAMPLE}\n[instruction]\nonce=['Alt+V']\ndeny=['0']"
    ))?;
    view.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "write file".into(),
            scope: "reviewed target".into(),
            preview: "review".into(),
            rememberable: true,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    });
    let trigger =
        |view: &mut crate::ui::View, chord| view.terminal_event(TerminalEvent::Key(press(chord))).1;
    let once = plain(Char('7'));
    assert!(trigger(&mut view, once).is_none());
    paint(&mut view, 18, 7);
    assert!(view.targets.decision.is_none());
    assert!(trigger(&mut view, once).is_none());
    for width in [40, 80, 128] {
        let screen = paint(&mut view, width, 24);
        assert!(
            screen.contains("7 once (Alt+7)") && screen.contains("0 deny (Alt+0)"),
            "{screen}"
        );
        assert!(!screen.contains("1 once") && !screen.contains("4 deny"));
        assert_eq!(view.targets.decision, Some(Context::Approval));
        assert!(trigger(&mut view, plain(Char('1'))).is_none());
        assert!(trigger(&mut view, alt(Char('1'))).is_none());
        assert!(
            view.terminal_event(TerminalEvent::Paste("7".into()))
                .1
                .is_none()
        );
        assert_eq!(
            trigger(&mut view, alt(Char('7'))).as_deref(),
            Some("/approval-once")
        );
        assert_eq!(
            trigger(&mut view, plain(Char('0'))).as_deref(),
            Some("/approval-deny")
        );
        view.terminal_event(TerminalEvent::Resize(12, 7));
        assert!(trigger(&mut view, once).is_none());
    }
    view.permission_prompt
        .as_mut()
        .unwrap()
        .display
        .rememberable = false;
    let screen = paint(&mut view, 80, 24);
    assert!(screen.contains("unavailable"));
    assert!(trigger(&mut view, plain(Char('2'))).is_none());
    view.permission_prompt = None;
    view.instruction_prompt = Some(InstructionPrompt {
        display: "claims".into(),
        persistent_allowed: false,
        scroll: 0,
    });
    assert!(trigger(&mut view, alt(Char('v'))).is_none());
    let screen = paint(&mut view, 80, 24);
    assert!(screen.contains("Alt+V continue once") && screen.contains("0 deny"));
    assert!(trigger(&mut view, plain(Char('1'))).is_none());
    assert!(trigger(&mut view, plain(Char('2'))).is_none());
    assert_eq!(
        trigger(&mut view, alt(Char('v'))).as_deref(),
        Some("/instruction-once")
    );
    assert_eq!(
        trigger(&mut view, plain(Char('0'))).as_deref(),
        Some("/instruction-deny")
    );
    Ok(())
}

#[test]
fn fold_and_latest_bindings_move_together_with_their_hints() -> anyhow::Result<()> {
    let mut keys = Keys::default();
    keys.configure("navigation.toggle_prompt = ['Alt+9']\nnavigation.latest = ['Alt+0']")?;
    assert!(keys.help().contains("toggle_prompt=Alt+9"));
    assert!(keys.help().contains("latest=Alt+0"));
    assert_eq!(keys.hint(Action::Latest, "Ctrl+PgDn"), "Alt+0");
    assert_eq!(keys.hint(Action::TogglePrompt, "Alt+8"), "Alt+9");
    assert!(keys.matches(Action::TogglePrompt, press(alt(Char('9')))));
    assert!(!keys.matches(Action::Latest, press(ctrl(PageDown))));
    assert!(
        keys.configure("navigation.toggle_prompt = ['Down']")
            .is_err()
    );
    Ok(())
}
