//! Native presentation, including real queued turns held at the provider.

use super::{palette::press, *};
use crossterm::event::KeyCode;
use std::fs;
use vt100::Color;

pub(super) const DARK: Color = Color::Rgb(15, 19, 30);
const PAPER: Color = Color::Rgb(226, 237, 232);
const EMBER: Color = Color::Rgb(29, 19, 26);

pub(super) fn background(terminal: &Terminal) -> Color {
    // The K in the header stays outside every modal overlay.
    terminal.frame().cell(0, 2).unwrap().bgcolor()
}

fn picker(terminal: &mut Terminal, choice: &str, color: Color) -> Result<()> {
    let ready = |terminal: &Terminal| {
        let text = terminal.screen();
        text.contains("Themes · live preview")
            && text.contains(choice)
            && text.contains("Esc back")
            && terminal.frame().hide_cursor()
            && background(terminal) == color
    };
    #[cfg(unix)]
    return terminal.wait("completed theme preview", READY, |terminal| {
        Ok(ready(terminal) && terminal.output.ends_with(b"\x1b[?25l"))
    });
    #[cfg(windows)]
    return terminal.wait("completed theme preview", READY, ready);
}

pub(super) fn preview_ember(terminal: &mut Terminal) -> Result<()> {
    press(terminal, KeyCode::F(1))?;
    terminal.send(b"ember")?;
    picker(terminal, "ember", EMBER)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_theme_preview_and_switch_preserve_queued_turn_and_draft() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        #[cfg(unix)]
        let config = sandbox.root.path().join("config/kuru");
        #[cfg(windows)]
        let config = sandbox.root.join("config/kuru");
        fs::create_dir(config.join("themes"))?;
        let path = config.join("themes/paper.toml");
        fs::write(&path, "base='light'\n[palette]\nbackground='#e2ede8'\n")?;
        let settings = config.join("config.toml");
        let source = format!("{}\n[ui]\ntheme='paper'\n", fs::read_to_string(&settings)?);
        fs::write(&settings, &source)?;
        let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
        ensure!(background(&terminal) == PAPER);
        fs::write(&path, "base='ember'")?;
        terminal.send(b"/theme dark\r")?;
        frame(&mut terminal, &["Theme · dark", "↵ send"])?;
        ensure!(background(&terminal) == DARK);
        terminal.resize(28, 80)?;
        terminal.send(b"/theme\r")?;
        picker(&mut terminal, "paper", DARK)?;
        ensure!(
            terminal
                .screen()
                .contains("What shall we explore or build?")
        );
        press(&mut terminal, KeyCode::Down)?;
        picker(&mut terminal, "light", Color::Rgb(248, 250, 252))?;
        press(&mut terminal, KeyCode::Esc)?;
        frame(&mut terminal, &["↵ send"])?;
        ensure!(background(&terminal) == DARK && requests.is_empty());
        terminal.resize(34, 120)?;

        terminal.send(b"opening thought\r")?;
        let opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        terminal.send(b"queued thought")?;
        press(&mut terminal, KeyCode::F(9))?;
        terminal.send(b"kept")?;
        #[cfg(unix)]
        terminal.send(b"\x1b[200~one\ntwo\nthree\nfour\x1b[201~")?;
        terminal.send(b"tail")?;
        // Leave the cursor at the paste boundary, away from the end of
        // the text. Both restored frames must keep that exact position.
        #[cfg(unix)]
        terminal.send(b"\x1b[D\x1b[D\x1b[D\x1b[D")?;
        #[cfg(windows)]
        for _ in 0..4 {
            terminal.committed_key(KeyCode::Left, crossterm::event::KeyModifiers::NONE)?;
        }
        #[cfg(unix)]
        let draft = &["Queued 1", "kept[paste ·", "tail", "Ctrl+G expand/compact"][..];
        #[cfg(windows)]
        let draft = &["Queued 1", "kepttail"][..];
        let wait = |terminal: &mut Terminal| -> Result<()> {
            #[cfg(unix)]
            frame(terminal, draft)?;
            #[cfg(windows)]
            {
                terminal.text(draft, READY)?;
                terminal.composer("kept")?;
            }
            Ok(())
        };
        wait(&mut terminal)?;
        let cursor = terminal.frame().cursor_position();
        preview_ember(&mut terminal)?;
        press(&mut terminal, KeyCode::Esc)?;
        wait(&mut terminal)?;
        ensure!(background(&terminal) == DARK);
        ensure!(terminal.frame().cursor_position() == cursor);
        press(&mut terminal, KeyCode::F(1))?;
        terminal.send(b"paper")?;
        picker(&mut terminal, "paper", PAPER)?;
        ensure!(terminal.screen().contains("kept") && terminal.screen().contains("Queued 1"));
        press(&mut terminal, KeyCode::Enter)?;
        wait(&mut terminal)?;
        ensure!(background(&terminal) == PAPER);
        ensure!(terminal.frame().cursor_position() == cursor);
        ensure!(requests.is_empty());

        preview_ember(&mut terminal)?;
        opening.send(Some("OPENING_DONE")).unwrap();
        let queued = next(&mut terminal, &mut requests, "queued thought", "fixture")?;
        picker(&mut terminal, "ember", EMBER)?;
        press(&mut terminal, KeyCode::Esc)?;
        queued.send(Some("QUEUED_DONE")).unwrap();
        #[cfg(unix)]
        frame(
            &mut terminal,
            &[
                "QUEUED_DONE",
                "2 turns",
                "kept[paste ·",
                "tail",
                "Ctrl+G expand/compact",
            ],
        )?;
        #[cfg(windows)]
        {
            terminal.text(&["QUEUED_DONE", "↵ send"], READY)?;
            terminal.composer("kept")?;
        }
        ensure!(background(&terminal) == PAPER && requests.is_empty());
        terminal.send(b"\x03")?;
        finish(&mut terminal)?;
        ensure!(fs::read_to_string(settings)? == source);
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_theme_auto_reports_after_the_first_frame_or_never() -> Result<()> {
    use super::super::editing::{Provider, submit_exact};
    const QUERY: &[u8] = b"\x1b]11;?\x1b\\";
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let provider = Provider::start(&sandbox).await?;
        for (width, term, answer, expected) in [
            (
                80,
                "xterm-256color",
                b"\x1b]11;rgb:FFFF/ffff/FFFF\x1b\\".as_slice(),
                Color::Rgb(248, 250, 252),
            ),
            (120, "xterm-256color", b"\x1b]11;rgb:00/01/00\x07", DARK),
            (80, "tmux-256color", b"", DARK),
        ] {
            let mut command = provider.command(&sandbox);
            command.args(["-c", "ui.theme='auto'"]).env("TERM", term);
            let mut terminal = Terminal::spawn(command, 32, width)?;
            terminal.wait(
                "first dark composer frame before background request",
                sandbox.startup_timeout,
                |terminal| {
                    Ok(terminal.completed_frame_after(0)
                        && terminal.output.ends_with(QUERY)
                        && terminal.screen().contains("↵ send")
                        && background(terminal) == DARK)
                },
            )?;
            terminal.send(b"keep ")?;
            frame(&mut terminal, &["keep", "↵ send"])?;
            if !answer.is_empty() {
                terminal.send(answer)?;
            }
            terminal.send(b"this prompt")?;
            frame(&mut terminal, &["keep this prompt", "↵ send"])?;
            ensure!(background(&terminal) == expected);
            ensure!(!terminal.screen().contains("rgb:"));
            ensure!(
                terminal
                    .output
                    .windows(QUERY.len())
                    .filter(|b| *b == QUERY)
                    .count()
                    == 1
            );
            submit_exact(&mut terminal, &provider, "keep this prompt")?;
        }
        let mut command = sandbox.command("demo");
        command.args(["-c", "ui.theme='auto'"]).env("NO_COLOR", "1");
        let mut terminal = Terminal::spawn(command, 30, 80)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        quit(&mut terminal)?;
        ensure!(!terminal.output.windows(QUERY.len()).any(|b| b == QUERY));
        let output = sandbox
            .command("demo")
            .args(["-c", "ui.theme='auto'", "config"])
            .output()?;
        ensure!(output.status.success());
        ensure!(!output.stdout.contains(&0x1b) && !output.stderr.contains(&0x1b));
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_theme_invalid_selection_reports_file_and_entry_and_restores_terminal() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        #[cfg(unix)]
        let directory = sandbox.root.path().join("config/kuru/themes");
        #[cfg(windows)]
        let directory = sandbox.root.join("config/kuru/themes");
        fs::create_dir(&directory)?;
        fs::write(
            directory.join("unknown.toml"),
            "[palette]\nwrong_role='private-value'",
        )?;
        fs::write(
            directory.join("invalid.toml"),
            "[palette]\nwarning='private-value'",
        )?;
        fs::create_dir(directory.join("unsafe.toml"))?;
        for (name, reason) in [
            ("invalid", "palette.warning"),
            ("unknown", "wrong_role"),
            ("unsafe", "open"),
            ("missing", "unknown ui.theme"),
        ] {
            let selector = format!("ui.theme='{name}'");
            #[cfg(unix)]
            let terminal = {
                let mut command = sandbox.command("demo");
                command.args(["-c", &selector]);
                let mut terminal = Terminal::spawn(command, 30, 80)?;
                let error = terminal.wait_exit(sandbox.startup_timeout).unwrap_err();
                ensure!(error.to_string().contains("child failed"), "{error:#}");
                terminal.assert_restored()?;
                terminal
            };
            #[cfg(windows)]
            let terminal = {
                let mut terminal =
                    sandbox.start(name, "app", &["-c", &selector], true, "demo", &[])?;
                let report = terminal.finish(sandbox.startup)?;
                ensure!(report["status"].as_i64().is_some_and(|value| value != 0));
                terminal
            };
            let output = String::from_utf8_lossy(&terminal.output);
            ensure!(
                output.contains(&format!("{name}.toml")) && output.contains(reason),
                "{output}"
            );
            ensure!(!output.contains("private-value") && !output.contains("\x1b[?1049h"));
        }
        Ok(())
    })
    .await
}
