use super::*;
use crate::ui::tests::{card_fixture, fixture};
use kuru_connectors::questions::{Input, Question};
use kuru_runtime::{ToolCardState, ToolOutcome};

fn terminal() -> (View, Plain) {
    let mut view = fixture();
    view.linear = true;
    (view, Plain::new(mpsc::channel(4).1))
}

fn paint(plain: &mut Plain, view: &mut View) -> String {
    let mut bytes = Vec::new();
    plain.present(&mut bytes, view, None, false).unwrap();
    String::from_utf8(bytes).unwrap()
}

fn press(plain: &mut Plain, view: &mut View, code: KeyCode) -> Option<String> {
    let event = TerminalEvent::Key(KeyEvent::new(code, KeyModifiers::NONE));
    let event = plain.choices.input(view, event)?;
    view.terminal_event(event).1
}

fn choose(plain: &mut Plain, view: &mut View, digit: char) -> Option<String> {
    assert!(press(plain, view, KeyCode::Char(digit)).is_none());
    paint(plain, view);
    press(plain, view, KeyCode::Enter)
}

#[test]
fn plain_actions_keep_grant_identity_and_restore_only_the_selected_queued_input() {
    let (mut v, mut p) = terminal();
    let grant = |name, persistent, label: &str| PermissionRow {
        scope: GrantScope::WholeTool {
            selector: PermissionSelector::Native { name },
        },
        persistent,
        label: label.into(),
    };
    v.permission_rows = Some(vec![
        grant(NativeTool::FileRead, false, "read once"),
        grant(NativeTool::Shell, true, "shell saved"),
    ]);
    let first = paint(&mut p, &mut v);
    assert!(
        first.contains("Session grant") && first.contains("read once"),
        "{first}"
    );
    assert!(!first.contains("shell saved"));
    assert!(choose(&mut p, &mut v, '1').is_none());
    let next = paint(&mut p, &mut v);
    assert!(
        next.contains("Persistent grant") && next.contains("shell saved"),
        "{next}"
    );
    assert_eq!(v.permission_selected, 1);
    assert_eq!(
        choose(&mut p, &mut v, '2').as_deref(),
        Some("/permissions-revoke")
    );
    assert_eq!(v.permission_selected, 1);
    press(&mut p, &mut v, KeyCode::Esc);
    assert!(v.permission_rows.is_none());

    v.begin_operation();
    for text in ["first input", "second input"] {
        v.paste(text);
        assert!(v.submit_or_queue(false).is_none());
    }
    assert_eq!(v.queue.len(), 2);
    paint(&mut p, &mut v);
    press(&mut p, &mut v, KeyCode::Enter);
    let controls = paint(&mut p, &mut v);
    assert!(
        controls.contains("Cancel current work") && controls.contains("Stop a read"),
        "{controls}"
    );
    let before = v.queue.selected().unwrap().1.to_string();
    assert!(controls.contains(&before));
    choose(&mut p, &mut v, '7');
    let after = paint(&mut p, &mut v);
    let selected = v.queue.selected().unwrap().1.to_string();
    assert_ne!(selected, before);
    assert!(after.contains(&selected));
    assert!(choose(&mut p, &mut v, '8').is_none());
    assert_eq!(v.input, selected);
    assert_eq!(v.queue.selected(), Some((0, before.as_str())));
}

#[test]
fn plain_public_message_navigation_speaks_the_selected_row_and_closes_without_copying() {
    use kuru_memory::{PublicTranscriptEntry, PublicTranscriptPage};
    let (mut v, mut p) = terminal();
    let message = |sequence, role: &str, body: &str| PublicTranscriptEntry::Legacy {
        sequence,
        message: kuru_core::Message::text(role, body),
    };
    v.transcript.install_newest(
        PublicTranscriptPage {
            session_id: "plain-session".into(),
            view: "main".into(),
            revision: "captured".into(),
            head_node_id: None,
            next: None,
            pending: None,
            total_rows: 2,
            records: vec![
                message(2, "assistant", "newer text"),
                message(1, "user", "older text"),
            ],
        },
        &str::to_owned,
    );
    paint(&mut p, &mut v);
    let id = v.transcript.items.last().unwrap().id.clone();
    v.transcript_navigation.select_message(id, true);
    let selected = paint(&mut p, &mut v);
    assert!(
        selected.contains("Copy selected message") && selected.contains("newer text"),
        "{selected}"
    );
    assert!(!selected.contains("older text"));
    choose(&mut p, &mut v, '2');
    let earlier = paint(&mut p, &mut v);
    assert!(
        earlier.contains("older text") && !earlier.contains("newer text"),
        "{earlier}"
    );
    press(&mut p, &mut v, KeyCode::Esc);
    assert!(!v.transcript_navigation.selection.keyboard);
    assert!(v.transcript_navigation.selection.message.is_none());
}

#[test]
fn local_progress_preserves_partially_typed_cancel() -> Result<()> {
    use kuru_connectors::permissions::review::ReviewSession;
    let (mut v, mut p) = terminal();
    v.permission_rows = Some(vec![]);
    v.automatic.session = Some(ReviewSession::new(Default::default())?);
    v.automatic.select(crate::ui::automatic::Tab::Review);
    v.automatic.choosing = true;
    v.automatic.index = 2;
    assert!(!v.local_progress(0));
    assert!(paint(&mut p, &mut v).contains("cancel download"));
    assert!(press(&mut p, &mut v, KeyCode::Char('4')).is_none());
    assert!(!v.local_progress(24));
    assert!(v.local_progress(25));
    let progress = paint(&mut p, &mut v);
    assert!(
        progress.contains("25% downloaded") && !progress.contains("Choice changed"),
        "{progress}"
    );
    assert_eq!(
        press(&mut p, &mut v, KeyCode::Enter).as_deref(),
        Some("/permissions local cancel")
    );
    Ok(())
}

#[test]
fn permission_review_uses_numbered_choices_and_a_private_field() -> Result<()> {
    use kuru_connectors::permissions::review::ReviewSession;
    let (mut v, mut p) = terminal();
    v.paste("unsent draft");
    v.permission_rows = Some(vec![]);
    v.automatic.session = Some(ReviewSession::new(Default::default())?);
    assert!(paint(&mut p, &mut v).contains("1. Next tab"));
    choose(&mut p, &mut v, '1');
    let menu = paint(&mut p, &mut v);
    assert!(
        menu.contains("Mode · Auto") && menu.contains("4. Change"),
        "{menu}"
    );
    assert_eq!(
        choose(&mut p, &mut v, '4').as_deref(),
        Some("/permissions explicit")
    );
    paint(&mut p, &mut v);
    choose(&mut p, &mut v, '3');
    assert!(paint(&mut p, &mut v).contains("Reviewer · Current provider"));
    choose(&mut p, &mut v, '4');
    assert!(paint(&mut p, &mut v).contains("Guidance · None"));
    choose(&mut p, &mut v, '5');
    assert!(paint(&mut p, &mut v).contains("1. Edit guidance"));
    choose(&mut p, &mut v, '1');
    assert!(paint(&mut p, &mut v).contains("Guidance>"));
    press(&mut p, &mut v, KeyCode::Char('X'));
    assert_eq!(press(&mut p, &mut v, KeyCode::Enter), None);
    assert!(paint(&mut p, &mut v).contains("Draft: X"));
    assert_eq!(
        choose(&mut p, &mut v, '3').as_deref(),
        Some("/permissions save")
    );
    assert_eq!(v.input, "unsent draft");
    Ok(())
}

#[test]
fn plain_editor_handoff_remeasures_the_terminal() {
    let (_, mut state) = terminal();
    state.echo.columns = usize::MAX;
    let mut display = Display::<ratatui::backend::TestBackend>::Linear(Box::new(state));
    display.resume().unwrap();
    assert!(matches!(
        display,
        Display::Linear(state) if state.echo.columns == echo::Echo::open().columns
    ));
}

#[test]
fn prompt_echo_is_quiet_and_works_with_wide_graphemes_without_cursor_addressing() {
    let (mut v, mut p) = terminal();
    p.echo.columns = 14;
    v.local_user = "river".to_owned();
    let first = paint(&mut p, &mut v);
    assert!(first.contains("Local user: river"));
    assert!(first.ends_with("You> "));
    assert!(paint(&mut p, &mut v).is_empty());
    for c in "é猫".chars() {
        press(&mut p, &mut v, KeyCode::Char(c));
        assert_eq!(paint(&mut p, &mut v), c.to_string());
    }
    press(&mut p, &mut v, KeyCode::Left);
    assert_eq!(paint(&mut p, &mut v), "\x08\x08");
    press(&mut p, &mut v, KeyCode::Char('x'));
    assert_eq!(paint(&mut p, &mut v), "x猫\x08\x08");
    v.notify("status\n1. deceptive\x1b[2J\u{202e}what");
    let notice = paint(&mut p, &mut v);
    assert!(notice.contains("\r\n  1. deceptive"));
    assert!(!notice.contains(['\x1b', '\u{202e}']));
    assert!(notice.ends_with("You> éx猫\x08\x08"));
    assert!(paint(&mut p, &mut v).is_empty());
    assert_eq!(v.input, "éx猫");
    assert_eq!(v.cursor, 3);
    press(&mut p, &mut v, KeyCode::Backspace);
    assert_eq!(paint(&mut p, &mut v), "\x08猫 \x08\x08\x08");
    v.paste("abcdefghijklmnopqrstuvwxyz");
    let mut output = paint(&mut p, &mut v);
    assert!(!output.contains('\x1b'));
    assert!(!output.contains("abcdefghijk"));
    p.echo.finish(&mut Vec::new()).unwrap();
    p.echo.columns = 1;
    output = paint(&mut p, &mut v);
    assert!(output.width() <= 1);
}

#[test]
fn completed_decisions_cannot_outlive_their_display_or_accept_a_pasted_answer() {
    let (mut v, mut p) = terminal();
    v.input = "draft".into();
    v.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "Write".into(),
            scope: "literal".into(),
            preview: "checked".into(),
            rememberable: false,
            remember_disabled_reason: Some("review only".into()),
        },
        whole_tool: false,
        scroll: 0,
    });
    assert!(
        p.present(&mut io::Cursor::new(&mut [0u8; 1][..]), &mut v, None, false)
            .is_err()
    );
    assert!(v.targets.decision.is_none());
    assert_eq!(choose(&mut p, &mut v, '2'), None);
    v.permission_prompt.as_mut().unwrap().display.scope = "other".into();
    let shown = paint(&mut p, &mut v);
    assert!(
        shown.contains("other") && shown.contains("review only") && !shown.contains("Always allow")
    );
    assert!(
        p.choices
            .input(&mut v, TerminalEvent::Paste("1".into()))
            .is_none()
    );
    assert_eq!(choose(&mut p, &mut v, '1'), None);
    press(&mut p, &mut v, KeyCode::Char('1'));
    v.permission_prompt.as_mut().unwrap().display.scope = "third".into();
    assert!(paint(&mut p, &mut v).contains("third"));
    assert_eq!(press(&mut p, &mut v, KeyCode::Enter), None);
    assert_eq!(
        choose(&mut p, &mut v, '4').as_deref(),
        Some("/approval-deny")
    );
    v.permission_prompt = None;
    v.instruction_prompt = Some(InstructionPrompt {
        display: "manifest".into(),
        persistent_allowed: true,
        scroll: 0,
    });
    assert!(paint(&mut p, &mut v).contains("2. Trust persistently"));
    assert_eq!(
        choose(&mut p, &mut v, '2').as_deref(),
        Some("/instruction-persist")
    );
    v.instruction_prompt.as_mut().unwrap().persistent_allowed = false;
    assert!(!paint(&mut p, &mut v).contains("persistently"));
    assert_eq!(
        press(&mut p, &mut v, KeyCode::Esc).as_deref(),
        Some("/instruction-deny")
    );
    assert_eq!(v.input, "draft");
}

#[test]
fn completed_mentions_send_as_text_and_an_open_mention_still_lists_paths() {
    let (mut v, mut p) = terminal();
    paint(&mut p, &mut v);
    for ch in "Ask @alice about this".chars() {
        press(&mut p, &mut v, KeyCode::Char(ch));
    }
    assert_eq!(
        press(&mut p, &mut v, KeyCode::Enter).as_deref(),
        Some("Ask @alice about this")
    );
    let (mut v, mut p) = terminal();
    press(&mut p, &mut v, KeyCode::Char('@'));
    assert_eq!(press(&mut p, &mut v, KeyCode::Enter), None);
    assert!(paint(&mut p, &mut v).contains("Project paths"));
}

#[test]
fn history_search_navigation_and_clear_do_not_repeat_speech() {
    use kuru_memory::{PublicTranscriptEntry, PublicTranscriptPage};
    let (mut v, mut p) = terminal();
    let page = |records: &[(i64, &str)]| PublicTranscriptPage {
        session_id: "plain-session".into(),
        view: "main".into(),
        revision: "captured".into(),
        head_node_id: None,
        next: None,
        pending: None,
        total_rows: records[0].0 as u64,
        records: records
            .iter()
            .map(|(sequence, body)| PublicTranscriptEntry::Legacy {
                sequence: *sequence,
                message: kuru_core::Message::text("user", *body),
            })
            .collect(),
    };
    let same = |name: &str| name.to_owned();
    let first = [(39, "current reply")];
    v.transcript.install_newest(page(&first), &same);
    let start = paint(&mut p, &mut v);
    assert!(
        start.contains("Earlier records") && start.contains("You: current reply"),
        "{start:?}"
    );
    for search in [true, false] {
        if search {
            v.transcript_search = Some(transcript::Search::new(
                transcript::Position::FollowTail,
                None,
            ));
        } else {
            v.transcript_navigation.selection.keyboard = true;
        }
        v.transcript
            .install_newest(page(&[(10, "historical")]), &same);
        let reading = paint(&mut p, &mut v);
        assert!(
            !reading.contains("You: historical") && !reading.contains("Earlier records"),
            "{reading:?}"
        );
        v.transcript_search = None;
        v.transcript_navigation.selection.keyboard = false;
        v.transcript.install_newest(page(&first), &same);
        assert!(!paint(&mut p, &mut v).contains("You: current reply"));
    }
    v.clear_visible_conversation();
    paint(&mut p, &mut v);
    v.transcript.push(("user".into(), "live draft".into()));
    assert!(paint(&mut p, &mut v).contains("You: live draft"));
    v.transcript
        .install_newest(page(&[(40, "fresh reply"), first[0]]), &same);
    let next = paint(&mut p, &mut v);
    assert!(
        next.contains("You: fresh reply")
            && !next.contains("You: current reply")
            && !next.contains("live draft")
            && !next.contains("Earlier records"),
        "{next:?}"
    );
}

#[test]
fn settled_projection_binds_the_same_message_once_and_preserves_distinct_local_repeats() {
    let (mut v, mut p) = terminal();
    v.transcript.push(("user".into(), "text".into()));
    assert!(paint(&mut p, &mut v).contains("You: text"));
    v.transcript.bind_user("plain-session", "origin", "main");
    assert!(paint(&mut p, &mut v).is_empty());
    v.transcript.push(("user".into(), "text".into()));
    v.transcript.bind_user("plain-session", "origin", "main");
    assert_eq!(paint(&mut p, &mut v).matches("You: text").count(), 1);
    v.active_operation_id = Some("retry-control-id".into());
    v.active_transcript_turn = Some(("origin".into(), "main".into()));
    v.complete_turn(TurnOutput {
        session: v.session.clone(),
        speaker: "part-a".into(),
        text: "words".into(),
        relationship: None,
        input_tokens: 12,
        output_tokens: 7,
        limited: true,
        limit_reasons: Some(vec![kuru_runtime::TurnLimitReason::PeerRounds]),
        response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
        events: vec![],
    });
    assert_eq!(
        v.transcript.items[2].turn_key, v.transcript.items[1].turn_key,
        "the retry answer belongs to the recorded submission"
    );
    let result = paint(&mut p, &mut v);
    assert!(
        result.contains("Speaker ")
            && result.contains("words")
            && result.contains("12 input tokens"),
        "{result}"
    );
    assert!(result.contains("peer-round budget reached"), "{result}");
    assert!(!result.contains("You: text"));
    assert!(paint(&mut p, &mut v).is_empty());
    v.select_session("changed".into());
    assert!(paint(&mut p, &mut v).contains("Session: changed"));
}

#[test]
fn tool_cards_never_expose_private_content_or_runtime_recovery_handles() {
    let (mut v, mut p) = terminal();
    let mut private = card_fixture("private", 1);
    let call = Arc::make_mut(&mut private);
    call.private_content = true;
    call.arguments = Some("PRIVATE_ARGS".into());
    call.output = Some("PRIVATE_REPLY".into());
    call.state = ToolCardState::Settled(ToolOutcome::Unknown);
    let mut shell = card_fixture("shell", 2);
    let call = Arc::make_mut(&mut shell);
    call.name = "shell".into();
    call.output = Some(
        r#"{"success":true,"stdout":"message","stderr":"","exit_code":0,"result_id":"private-id"}"#
            .into(),
    );
    v.refresh_tool_cards((vec![private.clone(), shell.clone()], 2));
    let rendered = paint(&mut p, &mut v);
    assert!(
        rendered.contains("Arguments and result withheld") && rendered.contains("Outcome unknown")
    );
    assert!(!rendered.contains("PRIVATE_") && !rendered.contains("message"));
    Arc::make_mut(&mut shell).state = ToolCardState::Settled(ToolOutcome::Cancelled);
    v.refresh_tool_cards((vec![private, shell], 2));
    let result = paint(&mut p, &mut v);
    assert!(
        result.contains("message")
            && !result.contains("private-id")
            && !result.contains("Tool 2 by"),
        "{result}"
    );
    assert!(paint(&mut p, &mut v).is_empty());
}

#[test]
fn choosing_a_personal_recipient_needs_a_second_deliberate_confirmation() {
    let (mut v, mut p) = terminal();
    v.account_feedback(crate::authentication::session::Feedback {
        gate: Some(crate::authentication::session::Gate::Review),
        review: Some("person-1".into()),
        ..Default::default()
    });
    let text = paint(&mut p, &mut v);
    assert!(text.contains("person-1") && !text.contains("Confirm sharing"));
    assert_eq!(choose(&mut p, &mut v, '1'), None);
    assert!(paint(&mut p, &mut v).contains("Confirm sharing"));
    assert_eq!(choose(&mut p, &mut v, '1').as_deref(), Some("/auth"));
    assert!(v.transcript.is_empty());
}

fn leave_field(plain: &mut Plain, view: &mut View) {
    let event = if cfg!(windows) {
        view.keys.press(KeyAction::Queue).unwrap()
    } else {
        TerminalEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
    };
    assert!(plain.choices.input(view, event).is_none());
}

#[test]
fn private_note_and_attachment_edits_use_their_own_buffers_until_review() {
    let (mut v, mut p) = terminal();
    v.input = "unsent draft".into();
    v.notes = Some(Box::new(notes::Panel::new(kuru_runtime::NotesView {
        mode: kuru_core::Mode::Ifs,
        identity: "witness".into(),
        requested_limit: 2,
        truncated: true,
        notes: vec![kuru_memory::StoredNote {
            sequence: 2,
            role: "note".into(),
            content: "Original".into(),
            origin: None,
            derived: None,
        }],
    })));
    assert!(paint(&mut p, &mut v).contains("1. Edit this note"));
    choose(&mut p, &mut v, '1');
    assert!(paint(&mut p, &mut v).contains("Replacement> Original"));
    assert_eq!(press(&mut p, &mut v, KeyCode::F(2)), None);
    press(&mut p, &mut v, KeyCode::Char('!'));
    leave_field(&mut p, &mut v);
    let review = paint(&mut p, &mut v);
    assert!(review.contains("Replacement: Original!") && review.contains("Confirm replacement"));
    assert_eq!(
        choose(&mut p, &mut v, '2').as_deref(),
        Some("/notes witness")
    );
    press(&mut p, &mut v, KeyCode::Esc);
    paint(&mut p, &mut v);
    choose(&mut p, &mut v, '2');
    assert!(paint(&mut p, &mut v).contains("History stays intact"));
    assert_eq!(
        choose(&mut p, &mut v, '1').as_deref(),
        Some("/notes witness")
    );
    v.notes = None;
    v.images.panel = Some(attachments::Panel::default());
    assert!(paint(&mut p, &mut v).contains("Edit project path"));
    choose(&mut p, &mut v, '1');
    assert!(paint(&mut p, &mut v).contains("Project path>"));
    for c in "cat.png".chars() {
        let key = TerminalEvent::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        let event = p.choices.input(&mut v, key).unwrap();
        assert!(matches!(v.image_event(&event), attachments::Action::Render));
    }
    leave_field(&mut p, &mut v);
    assert!(paint(&mut p, &mut v).contains("cat.png"));
    press(&mut p, &mut v, KeyCode::Char('2'));
    let event = p
        .choices
        .input(
            &mut v,
            TerminalEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        )
        .unwrap();
    assert!(
        matches!(v.image_event(&event),attachments::Action::Read(attachments::Source::File(path)) if path=="cat.png")
    );
    assert_eq!(v.input, "unsent draft");
    assert!(v.transcript.is_empty());
}

#[tokio::test]
async fn answer_stays_in_the_question_until_a_separate_reviewed_submission() {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::questions::{Answer, Request};
        let (mut v, mut p) = terminal();
        v.busy = true;
        v.input = "draft".into();
        let mut channel = question::Channel::default();
        let (tx, rx) = tokio::sync::oneshot::channel();
        channel.present(
            &mut v,
            question::Next::Ask(Request {
                question: Arc::new(Question {
                    requester: "Human-facing".into(),
                    message: "Proceed?".into(),
                    input: Input::PublicAnswer,
                }),
                reply: tx,
            }),
        );
        let shown = paint(&mut p, &mut v);
        assert!(
            shown.contains("saved in the public transcript")
                && shown.contains("1. Edit Your answer")
        );
        // The last digit and return from an interrupted draft must not select an answer.
        assert!(shown.contains("Press Enter to clear"), "{shown:?}");
        choose(&mut p, &mut v, '1');
        let cleared = paint(&mut p, &mut v);
        assert!(
            !cleared.contains("Response> ") && cleared.contains("Line cleared"),
            "{cleared:?}"
        );
        choose(&mut p, &mut v, '1');
        assert!(paint(&mut p, &mut v).contains("Response> "));
        assert!(
            p.choices
                .input(
                    &mut v,
                    TerminalEvent::Key(KeyEvent::new(KeyCode::F(9), KeyModifiers::NONE))
                )
                .is_none()
        );
        #[cfg(windows)]
        {
            paint(&mut p, &mut v);
            choose(&mut p, &mut v, '1');
            paint(&mut p, &mut v);
        }
        let paste = p
            .choices
            .input(&mut v, TerminalEvent::Paste("Approved wording".into()))
            .unwrap();
        let never = |_: String| async { panic!("not a link") };
        assert!(channel.input(&mut v, &paste, never));
        let edited = paint(&mut p, &mut v);
        assert!(
            edited.contains("Approved wording") && !edited.contains("Choice changed"),
            "{edited:?}"
        );
        assert!(v.targets.question.is_none());
        leave_field(&mut p, &mut v);
        assert!(paint(&mut p, &mut v).contains("Your answer: Approved wording"));
        press(&mut p, &mut v, KeyCode::Char('2'));
        let submit = p
            .choices
            .input(
                &mut v,
                TerminalEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            )
            .unwrap();
        assert!(channel.input(&mut v, &submit, never));
        assert!(matches!(rx.await.unwrap(),Answer::Accept(edits) if edits==["Approved wording"]));
        assert_eq!(v.input, "draft");
        assert!(v.transcript.is_empty());
    })
    .await
}

#[test]
fn review_controls_and_pick_lists_activate_only_the_selected_local_action() {
    let (mut v, mut p) = terminal();
    v.open_busy_roster();
    let items = paint(&mut p, &mut v);
    assert!(items.contains("Active roster") && items.contains("close"));
    press(&mut p, &mut v, KeyCode::Esc);
    assert!(v.review.is_none());
    v.open_picker(Picker::Efforts);
    let list = paint(&mut p, &mut v);
    assert!(list.contains("Effort") && list.contains("Filter options"));
    assert_eq!(
        choose(&mut p, &mut v, '1').as_deref(),
        Some("/effort default")
    );
    paint(&mut p, &mut v);
    v.open_picker(Picker::Modes);
    assert!(paint(&mut p, &mut v).contains("ifs"));
    assert_eq!(choose(&mut p, &mut v, '1').as_deref(), Some("/mode ifs"));
    v.open_picker(Picker::Themes);
    assert!(paint(&mut p, &mut v).contains("Theme"));
    choose(&mut p, &mut v, '1');
    assert!(v.picker.is_none());
    paint(&mut p, &mut v);
    v.open_picker(Picker::NoteOwners);
    assert!(paint(&mut p, &mut v).contains("Notes owner"));
    assert!(choose(&mut p, &mut v, '1').unwrap().starts_with("/notes "));
}

#[test]
fn summary_is_consumed_once_only_for_the_active_id() {
    let (mut v, _) = terminal();
    let (tx, rx) = mpsc::channel(4);
    let mut p = Plain::new(rx);
    v.active_operation_id = Some("now".into());
    for (turn, text) in [("old", "OLD"), ("now", "VISIBLE")] {
        tx.try_send(SpeakingSummary {
            turn_id: turn.into(),
            actor: "part-a".into(),
            request_round: 1,
            text: text.into(),
            truncated: true,
        })
        .unwrap();
    }
    let output = paint(&mut p, &mut v);
    assert!(
        output.contains("thinking summary (earlier text omitted): VISIBLE")
            && !output.contains("OLD")
    );
    assert!(paint(&mut p, &mut v).is_empty());
}

#[test]
fn identical_requests_must_be_announced_and_answered_individually() {
    let (mut v, mut p) = terminal();
    let prompt = PermissionPrompt {
        display: PermissionDisplay {
            label: "Write".into(),
            scope: "same.txt".into(),
            preview: "identical".into(),
            rememberable: true,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    };
    for interrupted in ["1", "1x", "1"] {
        // The shared local and attached delivery contract clears the target
        // before installing even an identical request.
        v.targets.decision = None;
        v.permission_prompt = Some(prompt.clone());
        let shown = paint(&mut p, &mut v);
        assert!(
            shown.contains("Tool approval: Write") && shown.contains("same.txt"),
            "{shown:?}"
        );
        for c in interrupted.chars() {
            press(&mut p, &mut v, KeyCode::Char(c));
            let output = paint(&mut p, &mut v);
            assert!(!output.contains("Tool approval"));
        }
        v.targets.decision = None;
        v.permission_prompt = Some(prompt.clone());
        let next = paint(&mut p, &mut v);
        assert!(next.contains("Tool approval: Write") && next.contains("Press Enter to clear"));
        // The rest of a stale line must not approve the newly displayed request.
        assert!(press(&mut p, &mut v, KeyCode::Char('1')).is_none());
        assert!(press(&mut p, &mut v, KeyCode::Enter).is_none());
        paint(&mut p, &mut v);
        assert_eq!(
            choose(&mut p, &mut v, '1').as_deref(),
            Some("/approval-once")
        );
    }
}

#[test]
fn recalling_from_a_numbered_menu_only_fills_the_draft() {
    let (mut v, mut p) = terminal();
    press(&mut p, &mut v, KeyCode::Up);
    assert!(paint(&mut p, &mut v).contains("history · loading"));
    v.accept_history(
        v.history_request().unwrap(),
        Ok(kuru_memory::ComposerHistory {
            prompts: vec![kuru_memory::ComposerPrompt {
                session_id: v.session.clone(),
                text: "a recalled prompt".into(),
            }],
            limited: true,
        }),
    );
    let review = paint(&mut p, &mut v);
    assert!(
        review.contains("a recalled prompt")
            && review.contains("limited")
            && review.contains("1. Use in draft")
    );
    assert!(!review.contains("Esc draft"));
    assert!(choose(&mut p, &mut v, '1').is_none());
    assert!(v.recall.is_none());
    assert_eq!(v.input, "a recalled prompt");
    assert!(paint(&mut p, &mut v).contains("You> a recalled prompt"));
    assert!(v.transcript.is_empty());
}

#[test]
fn numbered_completion_only_fills_and_diff_review_uses_the_current_receipt() {
    let (mut v, mut p) = terminal();
    v.input = "/mode".into();
    v.cursor = v.input.len();
    v.refresh_palette();
    press(&mut p, &mut v, KeyCode::Tab);
    assert!(paint(&mut p, &mut v).contains("Fill command"));
    assert!(choose(&mut p, &mut v, '1').is_none());
    assert_eq!(v.input, "/mode");
    assert!(v.picker.is_none());
    v.input.clear();
    v.cursor = 0;
    assert!(paint(&mut p, &mut v).contains("You>"));
    let mut card = card_fixture("receipt", 1);
    let call = Arc::make_mut(&mut card);
    call.checkpoint_id = Some("checked".into());
    call.state = ToolCardState::Settled(ToolOutcome::Ok);
    v.refresh_tool_cards((vec![card], 0));
    v.select_tool_card(false);
    v.toggle_tool_card();
    press(&mut p, &mut v, KeyCode::Enter);
    assert!(paint(&mut p, &mut v).contains("Reading recorded change"));
    let mut diff = v.next_diff().unwrap();
    assert_eq!(diff.receipt, "checked");
    diff.diff = kuru_connectors::CheckpointDiff::Unavailable {
        reason: "file is no longer present",
    };
    assert!(v.accept_diff(diff));
    let output = paint(&mut p, &mut v);
    assert!(output.contains("file is no longer present"));
    assert!(paint(&mut p, &mut v).is_empty());
}
