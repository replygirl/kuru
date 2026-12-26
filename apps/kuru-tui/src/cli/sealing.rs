//! Terminal-only recovery outside chat, command arguments and receipts.

use std::{
    io::{self, IsTerminal, Write},
    sync::{Arc, Weak},
    time::Duration,
};

use anyhow::{Result, bail, ensure};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal::enable_raw_mode,
};
use futures::FutureExt;
use kuru_memory::{OpenOptions, RecoveryPresentation};
use zeroize::Zeroizing;

use super::{Cli, Command, MemoryCommand};

pub(super) fn check(cli: &Cli) -> Result<()> {
    if let Some(Command::Memory {
        command: MemoryCommand::Seal { yes },
        personal,
        separate_store,
    }) = &cli.command
    {
        ensure!(
            !personal && separate_store.is_none(),
            "sealing applies to the shared project only"
        );
        writeln!(
            io::stderr().lock(),
            "After validating and publishing the sealed copy, Kuru removes the project's plaintext store, including shared worktree memory. Earlier backups, exports and preserved SQLite input remain readable. Removal does not guarantee secure erasure."
        )?;
        if !yes {
            let user = super::profiles::Paths::resolve(cli)?.user;
            let command = super::profiles::command(
                user.launch_override(cli),
                cli.data_dir.is_some(),
                "memory seal --yes",
            );
            bail!("review the storage change before confirming with {command}");
        }
    }
    if cli.recover_memory {
        let supported = match &cli.command {
            None
            | Some(
                Command::Run { .. }
                | Command::Dream
                | Command::UndoDream
                | Command::Sessions { .. },
            ) => true,
            Some(Command::Memory {
                personal: false,
                command,
                ..
            }) => !matches!(
                command,
                MemoryCommand::Inventory
                    | MemoryCommand::Import { .. }
                    | MemoryCommand::Purge { .. }
                    | MemoryCommand::Parents { .. }
                    | MemoryCommand::Profile { .. }
            ),
            _ => false,
        };
        ensure!(
            supported,
            "--recover-memory requires one project or project backup"
        );
        ensure!(
            terminal(),
            "--recover-memory requires a terminal for hidden input"
        );
    }
    Ok(())
}

fn terminal() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

pub(super) async fn recover(options: &mut OpenOptions, requested: bool) -> Result<()> {
    if requested {
        let owner = Arc::new(());
        let mut reader = Reader::new(&owner)?;
        let mut key = tokio::task::spawn_blocking(move || {
            reader.input("Memory recovery key (hidden) > ", None)
        })
        .await??;
        options.recover_with(std::mem::take(&mut *key))?;
    }
    Ok(())
}

pub(super) async fn creation(options: &mut OpenOptions, interactive: bool) -> Result<()> {
    if options.config.seal_new && !options.read_only {
        let owner = Arc::new(());
        options
            .request_sealed_creation(presentation(interactive, &owner)?)
            .await?;
    }
    Ok(())
}

pub(super) fn presentation(
    interactive: bool,
    owner: &Arc<()>,
) -> Result<Option<RecoveryPresentation>> {
    if interactive && terminal() {
        let mut reader = Reader::new(owner)?;
        Ok(Some(Box::new(move |warning, key| {
            reader
                .input(
                    "Type saved and press Enter to confirm, or Esc to cancel > ",
                    Some((warning, key)),
                )
                .is_ok_and(|reply| reply.as_str() == "saved")
        })))
    } else {
        Ok(None)
    }
}

/// On Unix crossterm remembers the original terminal settings.
#[cfg(not(windows))]
struct Raw(bool);

#[cfg(not(windows))]
impl Raw {
    fn restore(&mut self) -> io::Result<()> {
        if self.0 {
            crossterm::terminal::disable_raw_mode()?;
            self.0 = false;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
impl Drop for Raw {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

/// Register before enrollment so a signal during keychain access also
/// stops the handoff. The worker cannot retain its async caller's lifetime.
struct Reader {
    owner: Weak<()>,
    interrupt: crate::headless::RunSignal,
}

impl Reader {
    fn new(owner: &Arc<()>) -> Result<Self> {
        let mut reader = Self {
            owner: Arc::downgrade(owner),
            interrupt: Box::pin(super::ctrl_c_cancellation()),
        };
        reader.check()?;
        Ok(reader)
    }

    fn check(&mut self) -> Result<()> {
        ensure!(self.owner.strong_count() != 0, "memory recovery cancelled");
        if let Some(signal) = self.interrupt.as_mut().now_or_never() {
            signal?;
            bail!("memory recovery cancelled");
        }
        Ok(())
    }

    fn input(
        &mut self,
        prompt: &str,
        disclosure: Option<(&str, &str)>,
    ) -> Result<Zeroizing<String>> {
        self.check()?;
        ensure!(terminal(), "memory recovery requires a terminal");
        // Windows crossterm enables echo unconditionally on raw-mode exit.
        // Restore the caller's exact modes directly, even on a write error.
        #[cfg(windows)]
        let mut raw = kuru_platform::windows::console::ConsoleModeGuard::capture_for_stderr()?;
        // Disable echo before inviting a paste.
        enable_raw_mode()?;
        #[cfg(not(windows))]
        let mut raw = Raw(true);
        if let Some((warning, key)) = disclosure {
            write!(io::stderr().lock(), "{warning}\r\n{key}\r\n")?;
        }
        write!(io::stderr().lock(), "{prompt}")?;
        let result = self.line();
        write!(io::stderr().lock(), "\r\n")?;
        raw.restore()?;
        let value = result?;
        self.check()?;
        Ok(value)
    }

    fn line(&mut self) -> Result<Zeroizing<String>> {
        // Reserve once. Even invalid input must be consumed through Enter
        // before restoring the terminal, without echo or a second allocation.
        const LIMIT: usize = 128;
        let mut value = Zeroizing::new(String::with_capacity(LIMIT));
        let mut invalid = false;
        loop {
            self.check()?;
            // Pace cancellation observation only. A person can spend as
            // long as needed saving the displayed key.
            if !event::poll(Duration::from_millis(100))? {
                continue;
            }
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Release {
                continue;
            }
            match key.code {
                KeyCode::Esc => bail!("memory recovery cancelled"),
                KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    bail!("memory recovery cancelled")
                }
                KeyCode::Enter => {
                    ensure!(!invalid, "invalid memory recovery input");
                    return Ok(value);
                }
                KeyCode::Backspace => {
                    value.pop();
                }
                KeyCode::Char(c) if c.is_ascii_graphic() && value.len() < LIMIT => value.push(c),
                _ => invalid = true,
            }
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
#[allow(
    dead_code,
    reason = "the shared PTY driver also exercises full conversations"
)]
#[path = "../../tests/support/terminal.rs"]
mod terminal;

#[cfg(all(test, unix))]
#[test]
fn first_handoff_returns_the_terminal_after_confirmation_or_interruption() -> Result<()> {
    const CASE: &str = "KURU_TEST_FIRST_HANDOFF";
    const MARKER: &str = "synthetic directory handoff";
    if let Ok(case) = std::env::var(CASE) {
        return tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let owner = Arc::new(());
                let present = presentation(true, &owner)?.expect("terminal attached");
                if case == "released" {
                    drop(owner);
                }
                let accepted =
                    tokio::task::spawn_blocking(move || present(MARKER, "synthetic")).await?;
                ensure!(accepted == (case == "confirm"));
                Ok(())
            });
    }
    for case in ["signal", "confirm", "released"] {
        let mut command = std::process::Command::new(std::env::current_exe()?);
        command.env(CASE, case).args([
            "--exact",
            "cli::sealing::first_handoff_returns_the_terminal_after_confirmation_or_interruption",
            "--nocapture",
        ]);
        let mut terminal = terminal::Terminal::spawn(command, 24, 80)?;
        if case != "released" {
            terminal.wait_text(&[MARKER, "Type saved and press Enter"], &[])?;
            if case == "signal" {
                terminal.interrupt()?;
            } else {
                terminal.send(b"saved\r")?;
            }
        }
        terminal.wait_exit(terminal::READY_TIMEOUT)?;
        terminal.assert_restored()?;
        ensure!(String::from_utf8_lossy(&terminal.output).contains(MARKER) == (case != "released"));
    }
    Ok(())
}
