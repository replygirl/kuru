use super::*;
use crate::ui::tests::fixture;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn toggle() -> TerminalEvent {
    TerminalEvent::Key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::ALT))
}

async fn surface() -> control::Surface {
    let opening = kuru_runtime::control::Host::from_page(&kuru_memory::PublicTranscriptPage {
        session_id: "plain-session".into(),
        view: "main".into(),
        revision: "1".into(),
        records: vec![],
        head_node_id: None,
        pending: None,
        next: None,
        total_rows: 0,
    })
    .unwrap();
    control::Surface::start(opening, None).await.unwrap()
}

fn reply(view: &mut View, turn: &str, name: &str, text: &str) {
    assert!(
        view.transcript
            .push_speaker((name.into(), text.into()), name)
    );
    view.transcript.bind_answer(&view.session, turn, "main");
    let id = view.transcript.item_id(view.transcript.len() - 1).unwrap();
    view.voice.offer(&view.transcript, id, name);
}

#[tokio::test]
async fn inactive_and_unavailable_routes_do_not_open_a_device() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        let mut speech = Controller::default();
        let control = surface().await;
        assert!(!view.voice.visible());
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        assert!(!speech.active() && speech.operation.is_none());
        speech.command(&mut view, "chatgpt").await;
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        assert_eq!(view.notice.as_deref(), Some(SIGN_IN));
        assert!(speech.route.is_none());
        assert!(!speech.active() && speech.operation.is_none());
        assert!(control.client.local_operation(false).is_ok());
        speech.command(&mut view, "").await;
        assert!(view.transcript.last().unwrap().1.contains("ChatGPT"));
        speech.command(&mut view, "off").await;
        assert!(!view.voice.visible());
    })
    .await
}

#[tokio::test]
async fn capture_waits_for_a_painted_frame_and_only_changes_the_draft() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        let mut speech = Controller::default();
        let control = surface().await;
        view.insert("draft ");
        speech.command(&mut view, "local").await;
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        assert!(!speech.active());
        assert!(matches!(speech.route, Some(Route::Local)));
        assert!(control.client.local_operation(false).is_err());
        assert!(view.voice.label(&view.keys).contains("Recording · local"));
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        assert!(speech.finish.is_cancelled());
        speech.accept(&mut view, Ok(Report::Draft("yes".into())));
        assert_eq!(view.input, "draft yes");
        assert!(view.transcript.is_empty() && !view.busy);
        assert!(control.client.local_operation(false).is_ok());
        view.insert("!");
        assert_eq!(view.input, "draft yes!");
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        let escape = TerminalEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(speech.input(&mut view, &escape, &control, None).await);
        assert!(speech.operation.is_none() && speech.route.is_none());
        assert_eq!(view.input, "draft yes!");
    })
    .await
}

#[tokio::test]
async fn capture_requires_the_visible_source_and_stops_when_focus_moves() {
    kuru_memory::test_support::closing(async {
        use ratatui::{Terminal, backend::TestBackend};
        let mut view = fixture();
        let mut speech = Controller::default();
        let control = surface().await;
        speech.command(&mut view, "local").await;
        view.insert("keep me");
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        let mut targets = crate::ui::pointer::Targets::default();
        for (width, visible) in [(80, true), (16, false)] {
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal
                .draw(|f| crate::ui::render::draw_with_targets(f, &view, &mut targets))
                .unwrap();
            assert_eq!(targets.voice_status, visible);
        }
        view.targets = targets;
        assert!(speech.after_frame(&mut view).await);
        assert!(!speech.active() && speech.operation.is_none());
        assert_eq!(view.voice.state, State::Idle);

        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        let cancel = speech.cancel.clone();
        assert!(
            !speech
                .input(&mut view, &TerminalEvent::FocusLost, &control, None)
                .await
        );
        assert!(cancel.is_cancelled());
        assert_eq!(view.input, "keep me");
        assert!(control.client.local_operation(false).is_ok());
        view.voice.source = Some(Source::ChatGpt);
        view.voice.state = State::Recording;
        assert!(!view.voice.shows_activity(18));
        assert!(view.voice.shows_activity(19));
        view.voice.state = State::Recognizing;
        assert!(!view.voice.shows_activity(21));
        assert!(view.voice.shows_activity(22));

        // A tiny frame must also suppress playback before opening the speaker.
        view.voice.state = State::Idle;
        speech.command(&mut view, "read on").await;
        reply(&mut view, "1", "Ada", "hello");
        speech.before_frame(&mut view).await;
        assert_eq!(view.voice.state, State::Playing);
        assert!(view.voice.shows_activity(15));
        let mut terminal = Terminal::new(TestBackend::new(14, 24)).unwrap();
        let mut targets = crate::ui::pointer::Targets::default();
        terminal
            .draw(|f| crate::ui::render::draw_with_targets(f, &view, &mut targets))
            .unwrap();
        assert!(!targets.voice_status);
        view.targets = targets;
        assert!(speech.after_frame(&mut view).await);
        assert!(!speech.active() && view.voice.pending.is_empty());
        assert_eq!(view.voice.state, State::Idle);
    })
    .await
}

#[tokio::test]
async fn pointer_motion_and_scroll_keep_dictation_until_an_edit() {
    kuru_memory::test_support::closing(async {
        use crossterm::event::{MouseEvent, MouseEventKind};
        let mut view = fixture();
        let mut speech = Controller::default();
        let control = surface().await;
        speech.command(&mut view, "local").await;
        for state in [State::Recording, State::Recognizing] {
            assert!(speech.input(&mut view, &toggle(), &control, None).await);
            // Exercise either side of the device handoff without opening a device.
            view.voice.state = state;
            let token = speech.cancel.clone();
            for kind in [MouseEventKind::Moved, MouseEventKind::ScrollUp] {
                let event = TerminalEvent::Mouse(MouseEvent {
                    kind,
                    column: 3,
                    row: 4,
                    modifiers: KeyModifiers::NONE,
                });
                assert!(!speech.input(&mut view, &event, &control, None).await);
                speech.before_frame(&mut view).await;
                assert_eq!(view.voice.state, state);
                assert!(!token.is_cancelled() && speech.operation.is_some());
            }
            let edit = TerminalEvent::Paste("draft".into());
            assert!(!speech.input(&mut view, &edit, &control, None).await);
            assert!(token.is_cancelled() && speech.operation.is_none());
        }
    })
    .await
}

fn review() -> crate::ui::InstructionPrompt {
    crate::ui::InstructionPrompt {
        display: "Allow?".into(),
        persistent_allowed: true,
        scroll: 0,
    }
}

#[tokio::test]
async fn playback_cancel_wins_one_press_over_work_and_review_but_interrupt_falls_through() {
    kuru_memory::test_support::closing(async {
        let control = surface().await;
        let escape = TerminalEvent::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        for busy in [true, false] {
            let mut view = fixture();
            let mut speech = Controller::default();
            speech.command(&mut view, "read on").await;
            reply(&mut view, "1", "Ada", "One");
            speech.before_frame(&mut view).await;
            assert_eq!(view.voice.state, State::Playing);
            let token = speech.cancel.clone();
            view.busy = busy;
            view.instruction_prompt = (!busy).then(review);
            assert!(speech.input(&mut view, &escape, &control, None).await);
            assert!(token.is_cancelled() && view.voice.state == State::Idle);
            assert_eq!(view.busy, busy);
            assert_eq!(view.instruction_prompt.is_some(), !busy);
            assert!(!speech.input(&mut view, &escape, &control, None).await);
            if busy {
                reply(&mut view, "2", "Ada", "Two");
                speech.before_frame(&mut view).await;
                assert_eq!(view.voice.state, State::Playing);
                let interrupt =
                    TerminalEvent::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
                assert!(!speech.input(&mut view, &interrupt, &control, None).await);
                assert_eq!(view.voice.state, State::Idle);
            }
        }
    })
    .await
}

#[tokio::test]
async fn new_replies_wait_for_focus_and_review_but_interrupted_playback_does_not_resume() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        let mut speech = Controller::default();
        speech.command(&mut view, "read on").await;
        view.focused = false;
        reply(&mut view, "1", "Ada", "One");
        speech.before_frame(&mut view).await;
        assert_eq!(view.voice.state, State::Idle);
        assert_eq!(view.voice.pending.len(), 1);
        view.focused = true;
        view.instruction_prompt = Some(review());
        reply(&mut view, "2", "Lin", "Two");
        speech.before_frame(&mut view).await;
        assert_eq!(view.voice.state, State::Idle);
        view.instruction_prompt = None;
        speech.before_frame(&mut view).await;
        assert_eq!(view.voice.state, State::Playing);
        assert_eq!(
            view.voice
                .pending
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>(),
            ["Ada. One", "Lin. Two"]
        );

        let control = surface().await;
        assert!(
            !speech
                .input(&mut view, &TerminalEvent::FocusLost, &control, None)
                .await
        );
        speech.before_frame(&mut view).await;
        assert_eq!(view.voice.state, State::Idle);
        assert!(view.voice.pending.is_empty());
    })
    .await
}

#[tokio::test]
async fn a_review_never_accepts_spoken_input_even_if_it_was_already_in_flight() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        let mut speech = Controller::default();
        let control = surface().await;
        speech.command(&mut view, "local").await;
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        view.instruction_prompt = Some(review());
        speech.accept(&mut view, Ok(Report::Draft("yes".into())));
        assert!(view.input.is_empty() && view.instruction_prompt.is_some());
        assert!(!speech.input(&mut view, &toggle(), &control, None).await);
        assert!(speech.operation.is_none());
        assert!(view.instruction_prompt.is_some());
    })
    .await
}

#[tokio::test]
async fn ordered_public_playback_excludes_unbound_private_and_hidden_information() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        let mut speech = Controller::default();
        reply(&mut view, "1", "Old", "old");
        speech.command(&mut view, "read on").await;
        speech.command(&mut view, "assign Ada kal").await;
        view.transcript.push(("user".into(), "input".into()));
        view.transcript.bind_user(&view.session, "2", "main");
        view.voice.offer(
            &view.transcript,
            view.transcript.item_id(1).unwrap(),
            "user",
        );
        view.transcript
            .push_speaker(("private".into(), "preview".into()), "private");
        view.voice.offer(
            &view.transcript,
            view.transcript.item_id(2).unwrap(),
            "private",
        );
        reply(&mut view, "2", "Ada", "One");
        let id = view.transcript.item_id(3).unwrap().clone();
        view.completion_metadata.insert(id, "withheld".into());
        view.transcript.push(("kuru".into(), "private tool".into()));
        reply(&mut view, "3", "Other", "Two");
        assert_eq!(
            view.voice.pending.iter().cloned().collect::<Vec<_>>(),
            [
                Speech {
                    voice: Voice::Kal,
                    text: "Ada. One".into()
                },
                Speech {
                    voice: Voice::Slt,
                    text: "Other. Two".into()
                },
            ]
        );
        speech.before_frame(&mut view).await;
        assert!(view.voice.label(&view.keys).contains("Playing · local"));
        let control = surface().await;
        speech.command(&mut view, "local").await;
        assert!(speech.input(&mut view, &toggle(), &control, None).await);
        assert!(view.voice.pending.is_empty());
        assert_eq!(view.voice.state, State::Recording);
        speech.command(&mut view, "off").await;
        assert!(view.voice.assigned.is_empty() && !view.voice.visible());
        assert_eq!(view.transcript.last().unwrap().1, "Two");
    })
    .await
}

#[test]
fn choices_are_explicit_and_assignment_errors_are_recoverable() {
    let keys = Keys::default();
    let mut v = Panel::default();
    for bad in [
        "read",
        "assign",
        "assign Jane any",
        "assign   kal",
        "assign \nA\u{1b} slt",
        "no",
    ] {
        assert_eq!(v.update(bad, &keys), HELP);
    }
    assert!(!v.visible());
    assert!(
        v.update("assign Ada Lovelace slt", &keys)
            .contains("Ada Lovelace")
    );
    assert_eq!(v.assigned["Ada Lovelace"], Voice::Slt);
    assert_eq!(v.update("read on", &keys), "Mic off · Read aloud local");
    assert_eq!(v.update("read off", &keys), "Mic off · Read aloud off");
    assert!(v.update("local", &keys).contains("Alt+V"));
    v.state = State::Recognizing;
    assert!(v.label(&keys).contains("Transcribing · local"));
    assert!(v.update("stop", &keys).contains("stopped"));
}
