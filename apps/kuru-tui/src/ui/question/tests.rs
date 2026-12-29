use anyhow::bail;
use crossterm::event::KeyEvent;
use kuru_connectors::questions::Field;
use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::{render, tests::fixture};

fn press(code: KeyCode) -> TerminalEvent {
    TerminalEvent::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

async fn unopened(_: String) -> anyhow::Result<()> {
    bail!("this form has no link")
}

/// Show one request the way the running terminal receives it.
async fn ask(
    sender: &Sender,
    channel: &mut Channel,
    view: &mut View,
    message: &str,
    input: Input,
) -> oneshot::Receiver<Answer> {
    let (reply, answer) = oneshot::channel();
    let question = Arc::new(Question {
        requester: "MCP · desk".into(),
        message: message.into(),
        input,
    });
    assert!(sender.try_send(Request { question, reply }).is_ok());
    let request = channel.next().await;
    channel.present(view, request);
    assert!(view.question.is_some());
    answer
}

/// Complete one frame. The cursor is reported only while it is on screen.
fn draw(view: &mut View, width: u16, height: u16) -> (Vec<String>, (u16, u16)) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut targets = Default::default();
    terminal
        .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
        .unwrap();
    view.targets = targets;
    let cursor = terminal.get_cursor_position().unwrap();
    let buffer = terminal.backend().buffer();
    let rows = (0..height)
        .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect())
        .collect();
    (rows, (cursor.x, cursor.y))
}

fn link() -> Input {
    Input::Link {
        host: "example.invalid".into(),
        url: "https://example.invalid/sign-in".into(),
    }
}

/// Handle one key, then complete the frame it asks for.
fn enter(channel: &mut Channel, view: &mut View, code: KeyCode, height: u16) -> String {
    assert!(channel.input(view, &press(code), unopened));
    draw(view, 80, height).0.join("\n")
}

fn long_form() -> Input {
    let field = |n| Field::text(&format!("field-{n}"), false);
    Input::Form((1..=12).map(field).collect())
}

#[tokio::test]
async fn a_long_form_shows_the_field_being_edited() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        view.busy = true;
        let mut channel = Channel::default();
        let sender = channel.start(None);
        let mut answer = ask(&sender, &mut channel, &mut view, "Details", long_form()).await;
        let (rows, _) = draw(&mut view, 80, 24);
        assert!(rows.iter().any(|row| row.contains("› field-1 ")));
        assert_eq!(view.targets.question, Some(false));
        for index in 2..=12 {
            let screen = enter(&mut channel, &mut view, KeyCode::Tab, 24);
            let field = format!("› field-{index} ");
            assert!(screen.contains(&field), "off screen: {field}\n{screen}");
        }
        for letter in "last".chars() {
            let key = press(KeyCode::Char(letter));
            assert!(channel.input(&mut view, &key, unopened));
            // An edit always needs a new frame before it can be sent.
            assert_eq!(view.targets.question, None);
            draw(&mut view, 80, 24);
        }
        let (rows, cursor) = draw(&mut view, 80, 24);
        let row = rows.iter().position(|row| row.contains("  last")).unwrap();
        assert_eq!(cursor, (7, row as u16));

        // Correcting an early field returns to it. F9 waits for the last page.
        let screen = enter(&mut channel, &mut view, KeyCode::Tab, 24);
        assert!(screen.contains("Details") && screen.contains("› field-1 "));
        let paste = TerminalEvent::Paste("first".into());
        assert!(channel.input(&mut view, &paste, unopened));
        let screen = draw(&mut view, 80, 24).0.join("\n");
        assert!(screen.contains("  first"), "{screen}");
        enter(&mut channel, &mut view, KeyCode::F(9), 24);
        assert!(answer.try_recv().is_err());
        enter(&mut channel, &mut view, KeyCode::PageDown, 24);
        enter(&mut channel, &mut view, KeyCode::F(9), 24);
        let Ok(Answer::Accept(values)) = answer.await else {
            panic!("the reviewed form was not sent");
        };
        assert_eq!((values[0].as_str(), values[11].as_str()), ("first", "last"));
    })
    .await
}

#[tokio::test]
async fn jumping_to_a_field_never_skips_an_unread_page() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        view.busy = true;
        let mut channel = Channel::default();
        let sender = channel.start(None);
        let mut answer = ask(&sender, &mut channel, &mut view, "Details", long_form()).await;
        draw(&mut view, 80, 16);
        let screen = enter(&mut channel, &mut view, KeyCode::BackTab, 16);
        assert!(screen.contains("› field-12 "), "{screen}");
        assert!(!screen.contains("F9 send"), "{screen}");
        for unanswered in [KeyCode::F(9), KeyCode::PageDown] {
            let screen = enter(&mut channel, &mut view, unanswered, 16);
            assert!(screen.contains("› field-12 "), "{screen}");
        }
        let screen = enter(&mut channel, &mut view, KeyCode::PageUp, 16);
        assert!(screen.contains("field-6 "), "{screen}");
        let screen = enter(&mut channel, &mut view, KeyCode::PageDown, 16);
        assert!(screen.contains("F9 send"), "{screen}");
        assert!(answer.try_recv().is_err());

        // A new size lays the form out again, so its pages are unread again.
        assert!(!channel.input(&mut view, &TerminalEvent::Resize(80, 16), unopened));
        let screen = draw(&mut view, 80, 16).0.join("\n");
        assert!(screen.contains("Details"), "{screen}");
        let screen = enter(&mut channel, &mut view, KeyCode::BackTab, 16);
        assert!(!screen.contains("F9 send"), "{screen}");
        enter(&mut channel, &mut view, KeyCode::F(9), 16);
        assert!(answer.try_recv().is_err());
    })
    .await
}

#[tokio::test]
async fn a_slow_browser_launcher_never_holds_up_the_terminal() {
    kuru_memory::test_support::closing(async {
        for opened in [true, false] {
            let mut view = fixture();
            view.busy = true;
            let mut channel = Channel::default();
            let sender = channel.start(None);
            let mut answer = ask(
                &sender,
                &mut channel,
                &mut view,
                "Connect your account",
                link(),
            )
            .await;
            draw(&mut view, 80, 24);
            let (launched, launcher) = oneshot::channel::<bool>();
            let launch = |url| async move {
                assert_eq!(url, "https://example.invalid/sign-in");
                anyhow::ensure!(launcher.await?, "no browser");
                Ok(())
            };
            // The launcher is still running when the key has been handled.
            assert!(channel.input(&mut view, &press(KeyCode::F(9)), launch));
            assert!(view.question.is_none());
            assert!(channel.enabled());
            assert!(answer.try_recv().is_err());
            launched.send(opened).unwrap();
            let settled = channel.next().await;
            channel.present(&mut view, settled);
            let answer = answer.await.unwrap();
            let notice = view.notice.as_deref().unwrap_or_default();
            if opened {
                assert!(matches!(answer, Answer::Accept(values) if values.is_empty()));
                assert!(notice.is_empty(), "{notice}");
            } else {
                assert!(matches!(answer, Answer::Cancel));
                assert!(notice.contains("Could not open the browser"), "{notice}");
            }
            // The next question of the same call still arrives.
            let _next = ask(&sender, &mut channel, &mut view, "Another step", link()).await;
        }
    })
    .await
}

#[tokio::test]
async fn message_lines_are_drawn_as_the_server_wrote_them() {
    kuru_memory::test_support::closing(async {
        let mut view = fixture();
        view.busy = true;
        let mut channel = Channel::default();
        let sender = channel.start(None);
        let message = "Deploy to production?\n\n- service: api\r\n\t- region: eu";
        let _answer = ask(&sender, &mut channel, &mut view, message, link()).await;
        let (rows, _) = draw(&mut view, 80, 24);
        let first = rows
            .iter()
            .position(|row| row.contains("Deploy to production?"))
            .unwrap();
        let shown = rows[first..first + 5]
            .iter()
            .map(|row| row.trim())
            .collect::<Vec<_>>();
        assert_eq!(
            shown,
            [
                "Deploy to production?",
                "",
                "- service: api",
                "- region: eu",
                "Open in browser · example.invalid"
            ]
        );
        // The literal tab adds four cells relative to the preceding bullet.
        assert_eq!(
            rows[first + 3].find("- region: eu").unwrap(),
            rows[first + 2].find("- service: api").unwrap() + 4
        );
    })
    .await
}
