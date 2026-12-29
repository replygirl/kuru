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
        let composer = format!("│ {text}");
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
async fn authored_mode_picker_searches_by_title_and_displays_the_file_identity() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let modes = config_path(&sandbox)
            .with_file_name("config")
            .join("kuru/modes");
        std::fs::create_dir_all(&modes)?;
        std::fs::write(
            modes.join("example.toml"),
            include_bytes!("../../../kuru-docs/public/workshop.toml"),
        )?;
        let (mut terminal, requests, _server) = launch(&sandbox).await?;
        terminal.send(b"/mode\r")?;
        #[cfg(unix)]
        terminal.wait_text(&["Modes", "Design workshop", "↵ selects"], &[])?;
        #[cfg(windows)]
        terminal.text(&["Modes", "Design workshop", "↵ selects"], READY)?;
        terminal.send(b"Design")?;
        let preview = [
            "◇ Design workshop",
            "Authored mode",
            "@workshop",
            "↵ selects",
        ];
        #[cfg(unix)]
        terminal.wait_text(&preview, &[])?;
        #[cfg(windows)]
        terminal.text(&preview, READY)?;
        capture_mode(&terminal, "picker")?;
        press(&mut terminal, KeyCode::Enter)?;
        frame(
            &mut terminal,
            &["Mode: @workshop", "Design workshop", "◇", "↵ send"],
        )?;
        capture_mode(&terminal, "active")?;
        terminal.send(b"/modes\r")?;
        frame(
            &mut terminal,
            &[
                "/modes ID for policy",
                "@workshop",
                "example.toml",
                "↵ send",
            ],
        )?;
        capture_mode(&terminal, "list")?;
        terminal.send(b"/mode ifs\r")?;
        frame(&mut terminal, &["Mode: ifs", "↵ send"])?;
        terminal.send(b"/mode @workshop\r")?;
        frame(&mut terminal, &["Design workshop", "◇", "↵ send"])?;
        quit(&mut terminal)?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn composed_picker_shows_members_and_policy_before_and_after_switch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let modes = config_path(&sandbox)
            .with_file_name("config")
            .join("kuru/modes");
        std::fs::create_dir_all(&modes)?;
        for (name, body) in [
            (
                "team.toml",
                include_str!("../../../kuru-docs/public/workshop.toml"),
            ),
            ("limits.toml", include_str!("limits.toml")),
            ("combined.toml", include_str!("combined.toml")),
        ] {
            std::fs::write(modes.join(name), body)?;
        }
        let (mut terminal, requests, _server) = launch(&sandbox).await?;
        terminal.send(b"/mode\r")?;
        #[cfg(unix)]
        terminal.wait_text(&["Modes", "Joint workshop", "↵ selects"], &[])?;
        #[cfg(windows)]
        terminal.text(&["Modes", "Joint workshop", "↵ selects"], READY)?;
        terminal.send(b"Joint")?;
        let preview = [
            "Joint workshop",
            "@workshop + @limits",
            "@combined",
            "↵ selects",
        ];
        #[cfg(unix)]
        terminal.wait_text(&preview, &[])?;
        #[cfg(windows)]
        terminal.text(&preview, READY)?;
        capture_mode(&terminal, "composition-picker")?;
        press(&mut terminal, KeyCode::Enter)?;
        frame(
            &mut terminal,
            &[
                "Mode: @combined",
                "@workshop + @limits",
                "visibility by @limits",
                "↵ send",
            ],
        )?;
        capture_mode(&terminal, "composition-active")?;
        terminal.send(b"/mode ifs\r")?;
        frame(&mut terminal, &["Mode: ifs", "↵ send"])?;
        quit(&mut terminal)?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

fn capture_mode(terminal: &Terminal, label: &str) -> Result<()> {
    if let Some(path) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
        std::fs::create_dir_all(&path)?;
        std::fs::write(
            std::path::PathBuf::from(path).join(format!("authored-{label}.txt")),
            terminal.screen(),
        )?;
    }
    Ok(())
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
                "/mode [NAME|@ID]",
                "Choose a framework mode",
                "/model [ID|@PART [ID|clear]]",
                "Choose a model",
                "/modes [NAME|@ID]",
                "1/3",
            ],
        )?;
        terminal.send(b"el")?;
        draft(
            &mut terminal,
            "/model",
            &["1/1", "/model [ID|@PART [ID|clear]]"],
        )?;
        ensure!(!terminal.screen().contains("Choose a framework mode"));
        press(&mut terminal, KeyCode::Backspace)?;
        draft(&mut terminal, "/mode", &["1/3"])?;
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
            &["[NAME|@ID]", "0/1", "↵ run as typed"],
        )?;
        press(&mut terminal, KeyCode::Down)?;
        draft(
            &mut terminal,
            "/mode po",
            &["› polyvagal", "1/1", "↵ accept"],
        )?;
        press(&mut terminal, KeyCode::Enter)?;
        draft(&mut terminal, "/mode polyvagal", &["0/1", "↵ run as typed"])?;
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn missing_authored_mode_requires_an_explicit_new_session_choice() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        for accept in [false, true] {
            let sandbox = Sandbox::warmed().await?;
            let args = ["--mode", "@missing"];
            #[cfg(unix)]
            let mut terminal = {
                let mut command = sandbox.command("demo");
                command.args(args);
                Terminal::spawn(command, 34, 100)?
            };
            #[cfg(windows)]
            let mut terminal = sandbox.start("choose-mode", "app", &args, true, "demo", &[])?;
            let notice = ["@missing", "file.missing", "Mode ID (blank to exit)"];
            #[cfg(unix)]
            terminal.wait_text(&notice, &[])?;
            #[cfg(windows)]
            terminal.text(&notice, READY)?;
            ensure!(!terminal.screen().contains("↵ send"));
            if accept {
                terminal.send(b"jungian\r")?;
                #[cfg(unix)]
                terminal.wait_composer_frame(&["Jungian", "↵ send"], sandbox.startup_timeout)?;
                #[cfg(windows)]
                terminal.frame_text(&["Jungian", "↵ send"], sandbox.startup)?;
                quit(&mut terminal)?;
            } else {
                terminal.send(b"\r")?;
                #[cfg(unix)]
                terminal.wait_exit(EXIT)?;
                #[cfg(windows)]
                assert_eq!(terminal.finish(EXIT)?["status"], 0);
                ensure!(!sandbox.data.join("memory").exists());
            }
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_checkin_off_while_busy_preserves_prior_queued_work() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        super::super::checkin_fixture::seed(&sandbox.data, &sandbox.project).await?;
        let (mut terminal, mut requests, _server) = start(&sandbox).await?;
        let _held = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        terminal.send(b"kept")?;
        press(&mut terminal, KeyCode::F(9))?;
        terminal.send(b"/checkins\r")?;
        draft(
            &mut terminal,
            "",
            &["Queued 1", "Daily limits (UTC)", "esc cancel"],
        )?;
        terminal.send(b"/checkins off all\r")?;
        draft(
            &mut terminal,
            "",
            &["Queued 1", "Turned off one check-in", "esc cancel"],
        )?;
        ensure!(
            super::super::checkin_fixture::policy(&sandbox.data)?
                .plans()
                .is_empty()
        );
        ensure!(!terminal.screen().contains("FAKE_PRIVATE"));
        capture_mode(&terminal, "checkins")?;
        press(&mut terminal, KeyCode::Esc)?;
        draft(&mut terminal, "kept", &["↵ send"])?;
        ensure!(requests.is_empty());
        terminal.send(b"\x03")?;
        finish(&mut terminal)
    })
    .await
}
