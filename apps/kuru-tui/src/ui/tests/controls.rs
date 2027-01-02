use super::message_selection::{paint, row};
use super::*;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

fn locate(frame: &[String], text: &str) -> (u16, u16) {
    let y = row(frame, text);
    let line = &frame[usize::from(y)];
    let i = line.find(text).unwrap();
    // The test backend includes a blank cell after wide graphemes.
    let x = unicode_segmentation::UnicodeSegmentation::graphemes(&line[..i], true).count() as u16;
    (x, y)
}

fn mouse(view: &mut View, (column, row): (u16, u16), modifiers: KeyModifiers) -> Option<String> {
    let event = TerminalEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers,
    });
    let event = view.screen_input(event)?;
    view.terminal_event(event).1
}

fn click(view: &mut View, frame: &[String], text: &str) -> Option<String> {
    mouse(view, locate(frame, text), KeyModifiers::NONE)
}

#[tokio::test]
async fn permission_conflict_keeps_a_stale_terminal_explicit_until_reload() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::permission_store::review::Preferences;
        use futures::FutureExt;
        use kuru_connectors::permissions::review::{
            Evidence, Judgment, PermissionMode, ReviewPass, ReviewSession, ReviewSource, Reviewer,
        };
        use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};

        let temp = tempfile::tempdir()?;
        let data = Directory::ensure_private(&temp.path().join("app"))?;
        let exclusion = DirectoryExclusion::new(data.path())?;
        let project = temp.path().join("project");
        std::fs::create_dir(&project)?;
        let root = Arc::new(Directory::open(
            &project,
            Privacy::Inherited,
            NameRetention::Pinned,
        )?);
        let service = PermissionService::unattended(&root, kuru_core::Config::default())?;
        let open = || Preferences::open(&data, root.clone(), &exclusion);
        let mut first = fixture();
        let mut stale = automatic::Controller::new(open()?, &mut first.automatic);
        let pending = ReviewSession::new(stale.preferences.settings())?;
        first.automatic.session = Some(pending.clone());

        // The current-thread executor never polls the real transfer before
        // cancellation. Use a handle an earlier turn could still hold.
        let reviewer = stale.reviewer.clone().unwrap();
        first.permission_command("local reinstall", &service, Some(&mut stale))?;
        first.permission_command("confirm", &service, Some(&mut stale))?;
        let evidence = Evidence {
            intent: "Write approved to guide.md.",
            guidance: "",
            tool: kuru_core::NativeTool::FileWrite,
            operation: "file_write",
            target: Some("guide.md"),
            arguments: &serde_json::json!({"path":"guide.md","content":"approved"}),
            shell: None,
        };
        let during = reviewer
            .assess(&evidence, ReviewPass::Fast)
            .now_or_never()
            .and_then(Result::ok)
            .map(|a| (a.judgment, a.input_tokens));
        let mut second = fixture();
        let mut current = automatic::Controller::new(open()?, &mut second.automatic);
        second.automatic.session = Some(ReviewSession::new(current.preferences.settings())?);
        second.permission_command("reviewer jev", &service, Some(&mut current))?;
        assert_eq!(open()?.settings().source, ReviewSource::Local);
        second.permission_command("confirm", &service, Some(&mut current))?;
        assert_eq!(open()?.settings().source, ReviewSource::Jev);
        first.permission_command("explicit", &service, Some(&mut stale))?;
        assert_eq!(pending.mode(), PermissionMode::Explicit);
        assert!(first.automatic.unavailable);
        first.permission_command("auto", &service, Some(&mut stale))?;
        assert_eq!(first.automatic.mode(), Some("Explicit"));
        assert!(first.automatic.session.is_none());
        assert_eq!(open()?.settings().source, ReviewSource::Jev);
        first.permission_command("local cancel", &service, Some(&mut stale))?;
        assert_eq!(
            (during, first.notice.as_deref()),
            (Some((Judgment::Ask, None)), Some("Canceling download…"))
        );
        let mut controller = Some(stale);
        let update = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            automatic::Controller::next(&mut controller),
        )
        .await?;
        assert!(matches!(&update, automatic::Update::Finished(Err(e)) if e.is_cancelled()));
        controller.as_mut().unwrap().update(&mut first, update);
        // The transfer is over, so the real missing-file check runs again.
        assert!(reviewer.assess(&evidence, ReviewPass::Fast).await.is_err());
        Ok(())
    })
    .await
}

#[test]
fn permission_session_switch_retires_host_consent_and_pending_controls() -> Result<()> {
    use kuru_connectors::permissions::review::{
        PermissionMode, ReviewSession, ReviewSettings, ReviewSource,
    };
    let mut view = fixture();
    let session = ReviewSession::new(ReviewSettings {
        unrestricted_shell: true,
        source: ReviewSource::Jev,
        guidance: "Review notes first.".into(),
        ..Default::default()
    })?;
    view.automatic.session = Some(session.clone());
    view.permission_rows = Some(Vec::new());
    view.automatic.confirm = Some(automatic::Confirm::HostShell);
    view.select_session(view.session.clone());
    assert!(session.settings().unrestricted_shell);
    view.select_session("different".into());
    assert_eq!(session.mode(), PermissionMode::Explicit);
    let active = view.automatic.session.as_ref().unwrap();
    assert!(!Arc::ptr_eq(active, &session));
    let settings = active.settings();
    assert!(active.recent().is_empty() && !settings.unrestricted_shell);
    assert_eq!(settings.mode, PermissionMode::Auto);
    assert_eq!(settings.source, ReviewSource::Jev);
    assert_eq!(settings.guidance, "Review notes first.");
    assert!(view.permission_rows.is_none() && view.automatic.confirm.is_none());
    Ok(())
}

#[test]
fn permission_prompt_cannot_confirm_or_edit_a_hidden_panel() -> Result<()> {
    use kuru_connectors::permissions::review::ReviewSession;
    let mut view = fixture();
    view.automatic.session = Some(ReviewSession::new(Default::default())?);
    view.permission_rows = Some(Vec::new());
    view.automatic.select(automatic::Tab::Review);
    view.automatic.confirm = Some(automatic::Confirm::Jev);
    let confirm = || TerminalEvent::Key(key(KeyCode::F(2)));
    paint(&mut view, 120, 35);
    assert_eq!(view.targets.confirmation, Some(KeyAction::GrantConfirm));
    view.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "native file write".into(),
            scope: "notes.txt".into(),
            preview: "preview".into(),
            rememberable: true,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    });
    assert_eq!(view.terminal_event(confirm()).1, None);
    paint(&mut view, 120, 35);
    assert_eq!(view.terminal_event(confirm()).1, None);
    view.automatic.confirm = None;
    view.automatic.editor = Some(automatic::Editor {
        value: String::new(),
        cursor: 0,
    });
    view.terminal_event(TerminalEvent::Key(key(KeyCode::Char('x'))));
    view.terminal_event(TerminalEvent::Paste("hidden".into()));
    assert!(view.automatic.editor.take().unwrap().value.is_empty());
    view.automatic.confirm = Some(automatic::Confirm::Jev);
    view.permission_prompt = None;
    assert_eq!(view.terminal_event(confirm()).1, None);
    paint(&mut view, 120, 35);
    assert_eq!(
        view.terminal_event(confirm()).1.as_deref(),
        Some("/permissions confirm")
    );
    Ok(())
}

#[test]
fn reviewer_confirmation_only_arms_after_a_complete_frame() -> Result<()> {
    use automatic::{Confirm, Tab};
    use kuru_connectors::permissions::review::ReviewSession;
    for confirm in [
        Confirm::Install,
        Confirm::Remove,
        Confirm::Jev,
        Confirm::HostShell,
    ] {
        let mut view = fixture();
        view.automatic.session = Some(ReviewSession::new(Default::default())?);
        view.automatic.select(Tab::Review);
        view.permission_rows = Some(vec![]);
        view.automatic.confirm = Some(confirm);
        let submit = |view: &mut View| {
            view.terminal_event(TerminalEvent::Key(key(KeyCode::F(2))))
                .1
        };
        assert!(submit(&mut view).is_none());
        for (w, h) in [(28, 10), (36, 16), (80, 8)] {
            paint(&mut view, w, h);
            assert!(view.targets.confirmation.is_none());
            assert!(submit(&mut view).is_none());
        }
        for w in [48, 52, 60, 80, 120] {
            let frame = paint(&mut view, w, 24);
            if view.targets.confirmation.is_some() {
                let text = frame.join(" ");
                for word in confirm.description().split_whitespace() {
                    assert!(text.contains(word), "{word} at {w} in {text}");
                }
            }
        }
        assert_eq!(submit(&mut view).as_deref(), Some("/permissions confirm"));
    }
    Ok(())
}

#[test]
fn inactive_session_actions_refuse_locally_and_keep_the_unsent_draft() {
    use SessionLifecycleState::{Active, Removed};
    let mut view = fixture();
    view.paste("private draft");
    let restore = KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL);
    let fork = KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL);
    for (state, event, reason) in [
        (Active, key(KeyCode::Delete), "another session"),
        (Active, restore, "already active"),
        (Active, fork, "no settled boundary"),
        (Removed, fork, "Restore this session"),
        (Removed, key(KeyCode::Delete), "already removed"),
        (Removed, key(KeyCode::Enter), "before resume"),
    ] {
        let id = if state == Active {
            &view.session
        } else {
            "old"
        };
        view.sessions = vec![session_summary(id, state, None)];
        view.open_picker(Picker::Sessions);
        assert_eq!(view.key(event), None);
        assert!(
            view.notice.as_deref().is_some_and(|m| m.contains(reason)),
            "{reason}: {:?}",
            view.notice
        );
        assert_eq!(view.input, "private draft");
    }
    view.open_picker(Picker::Sessions);
    assert_eq!(view.key(restore).as_deref(), Some("/session-restore old"));
}

#[test]
fn public_search_steps_by_utf8_byte_in_one_visible_row_before_requesting_older_pages() {
    let mut view = fixture();
    view.paste("draft 猫");
    let row = public_read_page(2, "猫 and 猫", Some(public_read_cursor(1)));
    view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
    for code in [KeyCode::Char('猫'), KeyCode::Char('x'), KeyCode::Backspace] {
        view.key(key(code));
    }
    assert_eq!(view.transcript_search.as_ref().unwrap().query, "猫");
    install_public_read(&mut view, PublicReadKind::Search("猫".into()), Ok(row));
    for offset in [0, "猫 and ".len()] {
        if offset > 0 {
            view.key(key(KeyCode::Enter));
        }
        let search = view.transcript_search.as_ref().unwrap();
        assert!(!search.requested);
        let (item, end) = search.last_match.as_ref().unwrap();
        assert_eq!(*end, offset + "猫".len());
        assert_eq!(
            view.transcript_navigation.match_byte,
            Some((item.clone(), offset))
        );
    }
    view.key(key(KeyCode::Enter));
    let search = view.transcript_search.as_ref().unwrap();
    assert!(search.requested && search.last_match.is_none());
    view.key(key(KeyCode::Esc));
    assert_eq!(view.input, "draft 猫");
}

#[test]
fn worker_and_consent_notices_keep_uncertain_and_refused_effects_distinct() {
    use kuru_core::interaction::{Refusal, Step};
    use kuru_runtime::{Consent, InteractionNotice, WorkerState};
    let view = fixture();
    for (state, requests, expected) in [
        (WorkerState::Started, 0, "started"),
        (WorkerState::ToolReturned, 1, "tool returned · 1 request"),
        (WorkerState::ToolFailed, 2, "tool failed · 2 requests"),
        (WorkerState::Unconfirmed, 1, "outcome unknown · 1 request"),
        (WorkerState::Returned, 0, "returned"),
        (WorkerState::Limited, 0, "limited"),
        (WorkerState::Failed, 0, "failed"),
        (WorkerState::Cancelled, 0, "cancelled"),
        (WorkerState::PermissionRequired, 0, "permission required"),
        (WorkerState::Denied, 0, "denied"),
    ] {
        let (title, detail) = view.interaction_label(&InteractionNotice::Worker {
            ordinal: 3,
            state,
            requests,
        });
        assert_eq!(title, "worker 3");
        assert_eq!(detail, expected);
    }
    for (step, decision, consequence, label, effect) in [
        (
            Step::Join,
            Consent::Accepted,
            None,
            "join · accepted",
            "this turn",
        ),
        (
            Step::Work,
            Consent::Declined,
            Some(Refusal::Hold),
            "work · declined",
            "on hold this turn",
        ),
        (
            Step::Work,
            Consent::Unanswered,
            None,
            "work · unanswered",
            "this turn",
        ),
        (
            Step::Join,
            Consent::Missing,
            Some(Refusal::Hold),
            "join · needs consent",
            "blocked until accepted",
        ),
    ] {
        let (title, detail) = view.interaction_label(&InteractionNotice::Consent {
            holder: "part-a".into(),
            step,
            decision,
            consequence,
        });
        assert_eq!(title, label);
        assert!(detail.ends_with(effect), "{detail}");
    }
}

#[test]
fn permission_guidance_survives_reopen_but_shell_consent_ends_with_the_session() -> Result<()> {
    use crate::permission_store::review::Preferences;
    use kuru_connectors::permissions::review::{
        MAX_GUIDANCE, PermissionMode, ReviewSession, ReviewSource,
    };
    use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};

    let temp = tempfile::tempdir()?;
    let data = Directory::ensure_private(&temp.path().join("data"))?;
    let exclusion = DirectoryExclusion::new(data.path())?;
    let project = temp.path().join("project");
    std::fs::create_dir(&project)?;
    let root = Arc::new(Directory::open(
        &project,
        Privacy::Inherited,
        NameRetention::Pinned,
    )?);
    let service = PermissionService::unattended(&root, kuru_core::Config::default())?;
    let open = || Preferences::open(&data, root.clone(), &exclusion);
    let mut view = fixture();
    view.paste("ordinary draft");
    let mut controller = automatic::Controller::new(open()?, &mut view.automatic);
    let session = ReviewSession::new(controller.preferences.settings())?;
    view.automatic.session = Some(session.clone());
    let mut run = |view: &mut View, args: &str| {
        view.permission_command(args, &service, Some(&mut controller))
    };

    run(&mut view, "guidance")?;
    view.automatic.paste("AB");
    for code in [
        KeyCode::Home,
        KeyCode::Delete,
        KeyCode::End,
        KeyCode::Backspace,
    ] {
        assert!(view.permission_key(key(code)).is_none());
    }
    view.automatic.paste("Review 界 docs");
    let editing = paint(&mut view, 120, 33).join("\n");
    assert!(editing.contains("Private guidance") && editing.contains("Review 界"));
    for code in [
        KeyCode::Left,
        KeyCode::Char('x'),
        KeyCode::Backspace,
        KeyCode::Right,
    ] {
        assert!(view.permission_key(key(code)).is_none());
    }
    view.automatic.paste(&"x".repeat(MAX_GUIDANCE + 1));
    assert!(view.automatic.message.contains("one plain line"));
    assert_eq!(
        view.automatic.editor.as_ref().unwrap().value,
        "Review 界 docs"
    );
    assert_eq!(
        view.permission_key(key(KeyCode::Enter)).as_deref(),
        Some("/permissions save")
    );
    run(&mut view, "save")?;
    assert_eq!(open()?.settings().guidance, "Review 界 docs");
    assert_eq!(view.automatic.message, "Guidance saved privately");
    run(&mut view, "shell review")?;
    assert!(!session.settings().unrestricted_shell);
    assert!(view.automatic.detail().contains("this session"));
    assert!(view.permission_key(key(KeyCode::Esc)).is_none());
    run(&mut view, "confirm")?;
    assert!(!session.settings().unrestricted_shell);
    run(&mut view, "shell review")?;
    let enter = || TerminalEvent::Key(key(KeyCode::F(2)));
    let small = paint(&mut view, 39, 20).join("\n");
    assert!(small.contains("Enlarge"), "{small}");
    assert!(view.terminal_event(enter()).1.is_none());
    assert!(!session.settings().unrestricted_shell);
    let large = paint(&mut view, 120, 33).join("\n");
    assert!(
        large.contains("Host shell") && large.contains("change files"),
        "{large}"
    );
    assert_eq!(
        view.terminal_event(enter()).1.as_deref(),
        Some("/permissions confirm")
    );
    run(&mut view, "confirm")?;
    assert!(session.settings().unrestricted_shell);
    assert!(!open()?.settings().unrestricted_shell);
    run(&mut view, "explicit")?;
    assert!(view.automatic.submission_source().is_none());
    run(&mut view, "auto")?;
    assert_eq!(
        view.automatic.submission_source(),
        Some(ReviewSource::Provider)
    );
    view.automatic.switch_session();
    assert_eq!(session.mode(), PermissionMode::Explicit);
    assert!(
        !view
            .automatic
            .session
            .as_ref()
            .unwrap()
            .settings()
            .unrestricted_shell
    );
    assert_eq!(open()?.settings().guidance, "Review 界 docs");
    run(&mut view, "guidance")?;
    assert!(
        view.permission_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL))
            .is_none()
    );
    run(&mut view, "save")?;
    assert_eq!(view.automatic.message, "Guidance cleared");
    assert!(open()?.settings().guidance.is_empty());
    run(&mut view, "reviewer local")?;
    assert_eq!(view.automatic.confirm, Some(automatic::Confirm::Install));
    assert!(view.permission_key(key(KeyCode::Esc)).is_none());
    run(&mut view, "local cancel")?;
    assert_eq!(view.automatic.message, "No local download in progress");
    run(&mut view, "history")?;
    assert!(view.automatic.detail().contains("No automatic reviews"));
    assert_eq!(view.input, "ordinary draft");
    Ok(())
}

#[test]
fn permission_panel_clicks_select_visible_rows_and_preserve_the_draft() -> Result<()> {
    use crate::ui::automatic::Tab;
    use kuru_connectors::permissions::review::ReviewSession;
    for (w, h) in [(80, 24), (120, 35)] {
        let mut view = fixture();
        view.paste("still composing");
        view.automatic.session = Some(ReviewSession::new(Default::default())?);
        view.permission_rows = Some(vec![]);
        let grants = paint(&mut view, w, h);
        assert_eq!(click(&mut view, &grants, "Review"), None);
        assert_eq!(view.automatic.tab, Tab::Review);
        let review = paint(&mut view, w, h);
        assert!(
            review.iter().any(|line| line.contains("Mode · Auto")),
            "{review:?}"
        );
        assert_eq!(
            click(&mut view, &review, "↵ change").as_deref(),
            Some("/permissions explicit")
        );
        // A second click in the previous frame cannot toggle the mode twice.
        assert_eq!(click(&mut view, &review, "↵ change"), None);
        let review = paint(&mut view, w, h);
        assert_eq!(click(&mut view, &review, "Guidance ·"), None);
        let guidance = paint(&mut view, w, h);
        assert_eq!(click(&mut view, &guidance, "↵ change"), None);
        assert!(view.automatic.editor.is_some());
        for text in ["bad\u{202e}value", "bad\nvalue", "ok"] {
            view.terminal_event(TerminalEvent::Paste(text.into()));
        }
        assert_eq!(view.automatic.editor.as_ref().unwrap().value, "ok");
        view.key(key(KeyCode::Esc));
        let review = paint(&mut view, w, h);
        assert_eq!(click(&mut view, &review, "History"), None);
        assert_eq!(view.automatic.tab, Tab::History);
        let log = paint(&mut view, w, h);
        assert!(log.iter().any(|s| s.contains("No automatic reviews")));
        assert_eq!(click(&mut view, &log, "Grants"), None);
        assert_eq!(view.automatic.tab, Tab::Grants);
        assert_eq!(view.input, "still composing");
    }
    Ok(())
}

#[test]
fn visible_controls_respect_context_and_keep_provider_text_in_its_own_label() {
    for width in [80, 120] {
        let mut view = fixture();
        view.model = "F5 grant".into();
        view.paste("work in progress");
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "F5 grant"), None);
        assert_eq!(view.picker, Some(Picker::Models));
        let menu = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &menu, "Esc back"), None);
        assert!(view.picker.is_none());
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "F1 "), None);
        assert_eq!(view.picker, Some(Picker::Themes));
        let menu = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &menu, "Esc back"), None);
        assert_eq!(view.input, "work in progress");
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "/help").as_deref(), Some("/help"));
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "New line"), None);
        assert_eq!(view.input, "work in progress\n");
        // Undo is a lower priority hint. Give it enough room to be shown.
        let frame = paint(&mut view, 105, 35);
        assert_eq!(click(&mut view, &frame, "Ctrl+Z"), None);
        assert_eq!(view.input, "work in progress");
        let frame = paint(&mut view, width, 35);
        assert_eq!(
            click(&mut view, &frame, "↵ send").as_deref(),
            Some("work in progress")
        );
        assert!(view.input.is_empty());
    }
}

#[test]
fn select_a_filtered_scrolled_picker_row_or_reject_a_replaced_choice() {
    let mut view = fixture();
    let sample = view.models[0].clone();
    view.models = (0..48)
        .map(|i| ModelInfo {
            id: format!("pick-{i:02}"),
            ..sample.clone()
        })
        .collect();
    view.paste("draft intact");
    view.open_picker(Picker::Models);
    view.query = "pick-".into();
    view.selected = 43;
    let menu = paint(&mut view, 74, 14);
    assert_eq!(
        click(&mut view, &menu, "pick-42").as_deref(),
        Some("/model pick-42")
    );
    assert!(view.picker.is_none());
    assert_eq!(view.input, "draft intact");
    view.open_picker(Picker::Models);
    let menu = paint(&mut view, 74, 14);
    view.models.swap(0, 1);
    assert_eq!(click(&mut view, &menu, "pick-00"), None);
    assert_eq!(view.picker, Some(Picker::Models));
    let menu = paint(&mut view, 74, 14);
    view.terminal_event(TerminalEvent::Resize(72, 16));
    assert_eq!(click(&mut view, &menu, "pick-01"), None);
    assert!(view.picker.is_some());
}

#[test]
fn shift_click_keeps_the_grapheme_anchor_and_a_paste_is_one_undo() {
    let mut view = fixture();
    view.paste("a猫e\u{301}fg");
    paint(&mut view, 100, 28);
    let input = view.targets.input;
    let at = |col| (input.x + col, input.y);
    mouse(&mut view, at(1), KeyModifiers::NONE);
    mouse(&mut view, at(4), KeyModifiers::SHIFT);
    assert_eq!(&view.input[view.draft_selection().unwrap()], "猫e\u{301}");
    mouse(&mut view, at(5), KeyModifiers::SHIFT);
    assert_eq!(&view.input[view.draft_selection().unwrap()], "猫e\u{301}f");
    let selected = paint(&mut view, 100, 28);
    click(&mut view, &selected, "Esc clear");
    assert!(view.draft_selection().is_none());
    mouse(&mut view, at(1), KeyModifiers::NONE);
    mouse(&mut view, at(4), KeyModifiers::SHIFT);
    view.paste("X");
    assert_eq!(view.input, "aXfg");
    let frame = paint(&mut view, 100, 28);
    click(&mut view, &frame, "Undo");
    assert_eq!(view.input, "a猫e\u{301}fg");
}

#[test]
fn clicking_a_command_suggestion_fills_without_executing_and_preserves_a_draft() {
    let mut view = fixture();
    let frame = paint(&mut view, 100, 25);
    click(&mut view, &frame, "/ Commands");
    assert_eq!(view.input, "/");
    view.key(key(KeyCode::Char('h')));
    let choices = paint(&mut view, 100, 25);
    assert_eq!(click(&mut view, &choices, "/help"), None);
    assert_eq!(view.input.trim(), "/help");
    assert!(view.transcript.is_empty());
    let mut view = fixture();
    view.paste("still writing");
    let frame = paint(&mut view, 100, 25);
    assert_eq!(click(&mut view, &frame, "/ Commands"), None);
    assert_eq!(view.input, "still writing");
    let frame = paint(&mut view, 100, 25);
    click(&mut view, &frame, "@ Files");
    assert_eq!(view.input, "still writing @");
    assert!(view.mentions.is_some());
}

#[test]
fn queue_clicks_follow_the_selected_ticket_and_reject_shifted_rows() {
    let mut view = fixture();
    view.begin_operation();
    for draft in ["first draft", "second draft", "third draft"] {
        view.paste(draft);
        let frame = paint(&mut view, 125, 34);
        assert_eq!(click(&mut view, &frame, "queue"), None);
    }
    assert_eq!(view.queue.len(), 3);
    view.paste("live");
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "first draft");
    assert_eq!(view.queue.selected(), Some((0, "first draft")));
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "Alt+J");
    assert_eq!(view.queue.selected(), Some((1, "second draft")));
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "Alt+E");
    assert_eq!(view.input, "second draft\nlive");
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "first draft");
    let frame = paint(&mut view, 125, 34);
    view.queue_control(KeyAction::QueueDiscard);
    click(&mut view, &frame, "discard");
    assert_eq!(view.queue.selected(), Some((0, "third draft")));
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "discard");
    assert_eq!(view.queue.len(), 0);
}

#[test]
fn controls_do_not_activate_through_other_owners_or_without_mouse_capture() {
    let mut view = fixture();
    view.paste("keep");
    let frame = paint(&mut view, 80, 24);
    view.mouse_released = true;
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    view.mouse_released = false;
    view.account.reviewing = true;
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    view.account.reviewing = false;
    view.open_picker(Picker::Themes);
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    assert_eq!(view.input, "keep");
    assert_eq!(view.picker, Some(Picker::Themes));
}

#[test]
fn card_shortcuts_follow_the_wrapped_legend_and_selected_call() {
    for width in [80, 120] {
        let mut view = fixture();
        view.transcript
            .push(("user".into(), "check these files".into()));
        view.transcript.bind_user("plain-session", "turn", "main");
        view.refresh_tool_cards((vec![card_fixture("turn", 1)], 0));
        view.begin_operation();
        let frame = paint(&mut view, width, 34);
        click(&mut view, &frame, "F6 next");
        assert!(view.selected_tool_card.is_some());
        let frame = paint(&mut view, width, 34);
        click(&mut view, &frame, "F7 toggle");
        assert!(view.tool_cards[0].expanded);
        let frame = paint(&mut view, width, 34);
        view.selected_tool_card = None;
        assert_eq!(click(&mut view, &frame, "F8 stop read"), None);
        let frame = paint(&mut view, width, 34);
        click(&mut view, &frame, "Shift+F6 previous");
        assert!(view.selected_tool_card.is_some());
        let frame = paint(&mut view, width, 34);
        assert_eq!(
            click(&mut view, &frame, "F8 stop read").as_deref(),
            Some("/cancel-read")
        );
    }
}

#[test]
fn pending_keys_invalidate_obsolete_buttons_and_files_replace_a_selection_in_one_edit() {
    let mut view = fixture();
    view.paste("example");
    let frame = paint(&mut view, 90, 24);
    let typed = view
        .screen_input(TerminalEvent::Key(key(KeyCode::Char('!'))))
        .unwrap();
    view.terminal_event(typed);
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    assert_eq!(view.input, "example!");
    view.move_caret(3, true);
    let frame = paint(&mut view, 90, 30);
    click(&mut view, &frame, "@ Files");
    assert_eq!(view.input, "exa @");
    assert!(view.mentions.is_some());
    view.key(key(KeyCode::Esc));
    view.key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
    assert_eq!(view.input, "example!");
}

#[test]
fn footer_shortcuts_move_and_accept_without_activating_the_covered_toolbar() {
    let mut view = fixture();
    view.open_picker(Picker::Efforts);
    view.selected = 0;
    let menu = paint(&mut view, 98, 26);
    click(&mut view, &menu, "↓ move");
    assert_eq!(view.selected, 1);
    let menu = paint(&mut view, 98, 26);
    let choice = view.options()[1].clone();
    assert_eq!(
        click(&mut view, &menu, "↵ selects"),
        Some(format!("/effort {choice}"))
    );
    assert!(view.picker.is_none());
}

#[test]
fn shift_click_crosses_soft_wraps_and_selects_a_whole_collapsed_paste() {
    let mut view = fixture();
    paint(&mut view, 80, 28);
    let n = usize::from(view.targets.input.width);
    view.paste(&"x".repeat(n - 1));
    view.paste("猫tail");
    paint(&mut view, 80, 28);
    let input = view.targets.input;
    mouse(&mut view, (input.right() - 2, input.y), KeyModifiers::NONE);
    mouse(&mut view, (input.x + 2, input.y + 1), KeyModifiers::SHIFT);
    assert_eq!(&view.input[view.draft_selection().unwrap()], "x猫");

    let mut view = fixture();
    view.paste("猫");
    view.paste(&"a".repeat(600));
    view.paste("after");
    let frame = paint(&mut view, 80, 24);
    let (x, y) = locate(&frame, "[paste");
    mouse(&mut view, (x + 2, y), KeyModifiers::NONE);
    mouse(&mut view, (x + 20, y), KeyModifiers::SHIFT);
    assert_eq!(
        &view.input[view.draft_selection().unwrap()],
        "a".repeat(600)
    );
    assert_eq!(view.input.len(), "猫after".len() + 600);
}

#[test]
fn incomplete_labels_have_no_action_even_at_the_viewport_edge() {
    use ratatui::layout::Rect;
    let mut view = fixture();
    let row = Rect::new(4, 1, 10, 1);
    view.targets
        .label(row, 2, "Alt+D discard", KeyAction::QueueDiscard);
    view.targets.label(row, 4, "↵ send", KeyAction::Send);
    assert_eq!(view.targets.controls.len(), 1);
    assert_eq!(view.targets.controls[0].0, Rect::new(8, 1, 6, 1));
}

#[test]
fn an_old_button_cannot_submit_after_an_operation_changes() {
    let mut view = fixture();
    view.paste("work in progress");
    let frame = paint(&mut view, 90, 26);
    view.begin_operation();
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    assert_eq!(view.queue.len(), 0);
    view.queue.start(uuid::Uuid::new_v4());
    let busy = paint(&mut view, 90, 26);
    view.busy = false;
    view.settle();
    assert_eq!(click(&mut view, &busy, "↵ join"), None);
    assert_eq!(view.input, "work in progress");
    let frame = paint(&mut view, 90, 26);
    assert_eq!(click(&mut view, &frame, "/help").as_deref(), Some("/help"));
    assert_eq!(click(&mut view, &frame, "/help"), None);
}
