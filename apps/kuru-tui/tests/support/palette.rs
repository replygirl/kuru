//! Share the gated provider and completed-frame checks across PTYs and ConPTY.
use super::*;
use crossterm::event::KeyCode;

pub(super) fn press(terminal: &mut Terminal, key: KeyCode) -> Result<()> {
    #[cfg(windows)]
    return terminal.committed_key(key, crossterm::event::KeyModifiers::NONE);
    #[cfg(unix)]
    terminal.send(match key {
        KeyCode::Esc => b"\x1b",
        KeyCode::Tab => b"\t",
        KeyCode::F(9) => b"\x1b[20~",
        KeyCode::F(1) => b"\x1bOP",
        KeyCode::F(10) => b"\x1b[21~",
        KeyCode::Down => b"\x1b[B",
        KeyCode::Enter => b"\r",
        KeyCode::Backspace => b"\x7f",
        _ => unreachable!(),
    })
}

pub(super) fn draft(terminal: &mut Terminal, text: &str, expected: &[&str]) -> Result<()> {
    #[cfg(unix)]
    {
        let composer = format!("› {text}");
        let mut words = expected.to_vec();
        words.push(&composer);
        frame(terminal, &words)
    }
    #[cfg(windows)]
    {
        terminal.text(expected, READY)?;
        terminal.composer(text)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_palette_narrows_fills_and_runs_only_the_selected_command() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, requests, _server) = launch(&sandbox).await?;
        terminal.send(b"/mod")?;
        draft(
            &mut terminal,
            "/mod",
            &[
                "/mode ifs|polyvagal|freudian|jungian",
                "Choose a framework mode",
                "/model [@PART] [ID|clear]",
                "Choose a model",
                "1/2",
            ],
        )?;
        terminal.send(b"el")?;
        draft(
            &mut terminal,
            "/model",
            &["1/1", "/model [@PART] [ID|clear]"],
        )?;
        ensure!(!terminal.screen().contains("Choose a framework mode"));
        press(&mut terminal, KeyCode::Backspace)?;
        draft(&mut terminal, "/mode", &["1/2"])?;
        press(&mut terminal, KeyCode::Enter)?;
        #[cfg(unix)]
        terminal.wait_text(&["Modes", "↵ selects"], &[])?;
        #[cfg(windows)]
        terminal.text(&["Modes", "↵ selects"], READY)?;
        press(&mut terminal, KeyCode::Esc)?;
        frame(&mut terminal, &["↵ send"])?;

        terminal.send(b"/mod")?;
        press(&mut terminal, KeyCode::Tab)?;
        draft(&mut terminal, "/mode", &["Tab fill"])?;
        press(&mut terminal, KeyCode::Esc)?;
        draft(&mut terminal, "/mode", &["↵ send"])?;
        terminal.send(b" po")?;
        draft(
            &mut terminal,
            "/mode po",
            &["ifs|polyvagal|freudian|jungian", "0/1"],
        )?;
        press(&mut terminal, KeyCode::Down)?;
        draft(&mut terminal, "/mode po", &["› polyvagal", "1/1"])?;
        press(&mut terminal, KeyCode::Enter)?;
        draft(&mut terminal, "/mode polyvagal", &["0/1"])?;
        ensure!(requests.is_empty(), "completion dispatched a prompt");
        for _ in 0.."/mode polyvagal".len() {
            press(&mut terminal, KeyCode::Backspace)?;
        }
        frame(
            &mut terminal,
            &["What shall we explore or build?", "↵ send"],
        )?;
        terminal.send(b"/stat\r")?;
        frame(&mut terminal, &["Session:", "Project:", "↵ send"])?;
        ensure!(terminal.screen().matches("Session:").count() == 1);
        terminal.send(b"/reversibly")?;
        draft(
            &mut terminal,
            "/reversibly",
            &["0/1", "/session-remove SESSION"],
        )?;
        press(&mut terminal, KeyCode::Enter)?;
        frame(&mut terminal, &["Unknown command", "↵ send"])?;
        quit(&mut terminal)?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_palette_partial_quit_and_first_escape_leave_queued_work_intact() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, mut requests, _server) = start(&sandbox).await?;
        let _held = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        terminal.send(b"kept")?;
        press(&mut terminal, KeyCode::F(9))?;
        terminal.send(b"/qu")?;
        draft(&mut terminal, "/qu", &["Queued 1", "now /quit", "Tab fill"])?;
        press(&mut terminal, KeyCode::Enter)?;
        draft(&mut terminal, "/quit", &["Queued 1", "now /quit"])?;
        press(&mut terminal, KeyCode::Esc)?;
        draft(&mut terminal, "/quit", &["esc cancel", "Queued 1"])?;
        for _ in 0.."/quit".len() {
            press(&mut terminal, KeyCode::Backspace)?;
        }
        terminal.send(b"/file")?;
        press(&mut terminal, KeyCode::Tab)?;
        draft(
            &mut terminal,
            "/file-checkpoints",
            &["queue /file-checkpoints", "Queued 1"],
        )?;
        press(&mut terminal, KeyCode::Esc)?;
        draft(
            &mut terminal,
            "/file-checkpoints",
            &["esc cancel", "Queued 1"],
        )?;
        press(&mut terminal, KeyCode::Esc)?;
        draft(&mut terminal, "kept", &["/file-checkpoints", "↵ send"])?;
        ensure!(!terminal.screen().contains("Queued 1"));
        ensure!(requests.is_empty());
        terminal.send(b"\x03")?;
        finish(&mut terminal)
    })
    .await
}
