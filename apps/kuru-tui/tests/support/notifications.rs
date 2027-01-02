//! Observe actual wire events. A BEL ending an OSC title is not a bell.

use super::*;
use crossterm::event::KeyCode;
use std::num::NonZeroU16;
use vt100::{Callbacks, Parser, Screen};

const DESKTOP: &str = "\x1b]9;Kuru is ready\x1b\\\x07";
const KITTY: &[(&str, &str)] = &[("TERM", "xterm-kitty")];

#[derive(Default)]
struct Metadata {
    bells: usize,
    titles: Vec<String>,
}

impl Callbacks for Metadata {
    fn audible_bell(&mut self, _: &mut Screen) {
        self.bells += 1;
    }
    fn set_window_title(&mut self, _: &mut Screen, title: &[u8]) {
        self.titles
            .push(String::from_utf8_lossy(title).into_owned());
    }
}

fn parse((rows, cols): (NonZeroU16, NonZeroU16), bytes: &[u8]) -> Parser<Metadata> {
    let mut parser = Parser::new_with_callbacks(rows, cols, 0, Metadata::default());
    parser.process(bytes);
    parser
}

pub(super) fn bell_count(terminal: &Terminal) -> usize {
    parse(terminal.frame().size(), &terminal.output)
        .callbacks()
        .bells
}

#[test]
fn title_terminators_are_not_audible_bells() {
    let wire = b"\x1b]0;process\x07\x1b]2;session\x07\x07";
    let parser = parse(
        (NonZeroU16::new(30).unwrap(), NonZeroU16::new(80).unwrap()),
        wire,
    );
    assert_eq!(parser.callbacks().bells, 1);
}

fn observe(terminal: &Terminal, count: usize) -> Result<()> {
    let parser = parse(terminal.frame().size(), &terminal.output);
    let metadata = parser.callbacks();
    ensure!(
        metadata.bells == count,
        "expected {count} bells, saw {}",
        metadata.bells
    );
    let wire = String::from_utf8_lossy(&terminal.output);
    let desktop = if cfg!(unix) { count } else { 0 };
    ensure!(
        wire.matches("\x1b]9;").count() == desktop && wire.matches(DESKTOP).count() == desktop,
        "unexpected desktop notification after {count} events"
    );
    ensure!(!terminal.screen().contains("Kuru is ready"));
    ensure!(
        metadata
            .titles
            .iter()
            .all(|title| !title.contains("PRIVATE"))
    );
    #[cfg(unix)]
    {
        ensure!(metadata.titles.len() == 1);
        let suffix = metadata.titles[0]
            .strip_prefix("Kuru | ")
            .context("session title")?;
        ensure!(
            (1..=32).contains(&suffix.len())
                && suffix
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        );
    }
    Ok(())
}

fn away(terminal: &mut Terminal) -> Result<()> {
    #[cfg(unix)]
    terminal.send(b"\x1b[O")?;
    #[cfg(windows)]
    terminal.focus(false)?;
    // Acknowledging this later input on screen proves the earlier focus
    // event reached the TUI before the provider is allowed to finish.
    terminal.send(b"~")?;
    palette::draft(terminal, "~", &[])?;
    palette::press(terminal, KeyCode::Backspace)?;
    frame(terminal, &["Keep your next thought here"])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_notifications_follow_focus_completion_and_new_review_only() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, mut requests, _server) = launch_with_hints(&sandbox, KITTY).await?;
        #[cfg(windows)]
        terminal.check_kuru_title()?;
        terminal.send(b"first\r")?;
        next(&mut terminal, &mut requests, "first", "fixture")?
            .send(Some("FIRST_DONE"))
            .unwrap();
        frame(&mut terminal, &["FIRST_DONE", "↵ send"])?;
        observe(&terminal, 0)?;

        terminal.send(b"PROMPT_PRIVATE\r")?;
        let held = next(&mut terminal, &mut requests, "PROMPT_PRIVATE", "fixture")?;
        away(&mut terminal)?;
        held.send(Some("ANSWER_PRIVATE")).unwrap();
        frame(&mut terminal, &["ANSWER_PRIVATE", "↵ send"])?;
        observe(&terminal, 1)?;
        terminal.send(b"/retry\r")?;
        frame(&mut terminal, &["Stored result reused", "↵ send"])?;
        ensure!(requests.is_empty());
        observe(&terminal, 1)?;

        terminal.send(b"request a write\r")?;
        next(&mut terminal, &mut requests, "request a write", "fixture")?
            .send(Some("write:TOOL_PRIVATE"))
            .unwrap();
        frame(&mut terminal, &["Permission request", "queued.txt"])?;
        observe(&terminal, 2)?;
        #[cfg(unix)]
        terminal.send(b"\x1b[I")?;
        #[cfg(windows)]
        terminal.focus(true)?;
        terminal.send(b"1")?;
        let accepted = next(&mut terminal, &mut requests, "request a write", "fixture")?;
        ensure!(std::fs::read_to_string(sandbox.project.join("queued.txt"))? == "TOOL_PRIVATE");
        accepted.send(Some("WRITE_DONE")).unwrap();
        frame(&mut terminal, &["WRITE_DONE", "↵ send"])?;
        observe(&terminal, 2)?;

        terminal.send(b"cancel this\r")?;
        let _cancelled = next(&mut terminal, &mut requests, "cancel this", "fixture")?;
        away(&mut terminal)?;
        palette::press(&mut terminal, KeyCode::Esc)?;
        frame(&mut terminal, &["Cancelled", "↵ send"])?;
        observe(&terminal, 2)?;
        quit(&mut terminal)?;
        observe(&terminal, 2)?;
        #[cfg(unix)]
        {
            let wire = String::from_utf8_lossy(&terminal.output);
            ensure!(
                wire.matches("\x1b[22;2t").count() == 1 && wire.matches("\x1b[23;2t").count() == 1
            );
            ensure!(
                wire.find("\x1b[22;2t") < wire.find("\x1b]2;")
                    && wire.find("\x1b]2;") < wire.find("\x1b[23;2t")
            );
        }
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_notifications_quieter_settings_forwarding_and_headless_output() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let config = sandbox.root.path().join("config/kuru/config.toml");
        let settings = std::fs::read_to_string(&config)?;
        // Keep one provider destination across all preference changes.
        // A new port requires another disclosure before the composer opens.
        let (mut requests, _server) = scripted_provider(&sandbox, "").await?;
        let tmux = [
            ("TERM", "tmux-256color"),
            ("TMUX", "fixture"),
            ("WEZTERM_PANE", "0"),
        ];
        for (mode, env, bells, desktop, title) in [
            ("bell", KITTY, 1, 0, true),
            ("off", KITTY, 0, 0, true),
            ("desktop", &[("TERM", "xterm-256color")][..], 1, 0, true),
            ("desktop", &tmux[..], 1, 1, false),
        ] {
            std::fs::write(
                &config,
                format!("{settings}\n[ui]\nnotifications='{mode}'\n"),
            )?;
            let mut terminal = open_terminal(&sandbox, false, env)?;
            terminal.send(b"settings\r")?;
            let held = next(&mut terminal, &mut requests, "settings", "fixture")?;
            away(&mut terminal)?;
            held.send(Some("MODE_DONE")).unwrap();
            frame(&mut terminal, &["MODE_DONE", "↵ send"])?;
            quit(&mut terminal)?;
            let wire = String::from_utf8_lossy(&terminal.output);
            ensure!(wire.matches('\x07').count() == bells);
            ensure!(wire.matches("\x1b]9;").count() == desktop);
            let wrapper = "\x1bPtmux;\x1b\x1b]9;Kuru is ready\x1b\x1b\\\x1b\\\x07";
            ensure!(wire.matches(wrapper).count() == desktop);
            for seq in ["\x1b[22;2t", "\x1b]2;Kuru | ", "\x1b[23;2t"] {
                ensure!(wire.matches(seq).count() == usize::from(title));
            }
        }
        let output = sandbox
            .command("demo")
            .envs(KITTY.iter().copied())
            .args(["run", "HEADLESS_PRIVATE", "--json"])
            .output()?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        for bytes in [output.stdout, output.stderr] {
            ensure!(!bytes.contains(&0x1b) && !bytes.contains(&7));
        }
        Ok(())
    })
    .await
}
