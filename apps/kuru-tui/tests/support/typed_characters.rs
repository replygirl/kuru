//! Characters typed through the native console reach the draft and the prompt.

use super::{Request, SERIAL, Sandbox, Terminal, frame, launch, next, quit};
use anyhow::{Result, ensure};
use tokio::sync::mpsc;

/// Type `keys` and wait until the console has delivered all of them.
fn draft(terminal: &mut Terminal, keys: &str) -> Result<String> {
    terminal.send(keys.as_bytes())?;
    // Every fixture ends with this word.
    frame(terminal, &[" done"])?;
    Ok(terminal.screen())
}

/// Send the draft and check the exact prompt that the provider receives.
fn submit(
    terminal: &mut Terminal,
    requests: &mut mpsc::Receiver<Request>,
    expected: &str,
) -> Result<()> {
    terminal.send(b"\r")?;
    let reply = next(terminal, requests, expected, "fixture")?;
    let _ = reply.send(Some("TYPED_REPLY"));
    frame(terminal, &["TYPED_REPLY", "↵ send"])
}

/// The console types text it receives as key records. Punctuation and marks
/// missing from the keyboard layout become Alt codes. Letters stay keys.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_characters_missing_from_the_keyboard_layout_are_typed_exactly() -> Result<()> {
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let outcome = async {
        let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
        let text = "Plain text, then we’d “quote” this — or wait… with ж, é and 猫 done";
        let screen = draft(&mut terminal, text)?;
        ensure!(
            screen.contains(text),
            "expected draft {text:?} in:\n{screen}"
        );
        submit(&mut terminal, &mut requests, text)?;
        // The screen may draw a combining accent as one cell, so check only
        // the prompt.
        let combining = "cafe\u{301} done";
        draft(&mut terminal, combining)?;
        submit(&mut terminal, &mut requests, combining)?;
        quit(&mut terminal)
    }
    .await;
    sandbox.release(outcome)
}

/// One console key record in the form Windows Terminal sends: virtual key,
/// scan code, UTF-16 unit, down or up, modifier state and repeat count.
fn record(key: u16, unit: char, down: bool, state: u16) -> String {
    let (unit, down) = (u32::from(unit), u8::from(down));
    format!("\x1b[{key};0;{unit};{down};{state};1_")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_key_records_type_alt_codes_without_repeating_ordinary_releases() -> Result<()> {
    const SHIFT: u16 = 0x10;
    const ALT: u16 = 0x12;
    const SHIFT_HELD: u16 = 0x10;
    const ALT_HELD: u16 = 0x02;
    let press = |key, unit, state| record(key, unit, true, state);
    let release = |key, unit, state| record(key, unit, false, state);
    let tap = |text: &str| -> String {
        text.chars()
            .map(|c| press(0, c, 0) + &release(0, c, 0))
            .collect()
    };
    let keys = [
        // Shift goes up before A, so A's release carries a new character.
        press(SHIFT, '\0', SHIFT_HELD),
        press(0x41, 'A', SHIFT_HELD),
        release(SHIFT, '\0', 0),
        release(0x41, 'a', 0),
        // Two presses from a held key and one release.
        press(0x42, 'b', 0),
        press(0x42, 'b', 0),
        release(0x42, 'b', 0),
        // A German acute dead key: only its release carries a character.
        release(0xDD, '´', 0),
        press(0x45, 'é', 0),
        release(0x45, 'é', 0),
        // Alt+0146 on the number pad.
        press(ALT, '\0', ALT_HELD),
        press(0x60, '\0', ALT_HELD),
        release(0x60, '\0', ALT_HELD),
        press(0x61, '\0', ALT_HELD),
        release(0x61, '\0', ALT_HELD),
        press(0x64, '\0', ALT_HELD),
        release(0x64, '\0', ALT_HELD),
        press(0x66, '\0', ALT_HELD),
        release(0x66, '\0', ALT_HELD),
        release(ALT, '’', 0),
        tap(" one two"),
        // Alt+B moves back one word and types nothing.
        press(ALT, '\0', ALT_HELD),
        press(0x42, 'b', ALT_HELD),
        release(0x42, 'b', ALT_HELD),
        release(ALT, '\0', 0),
        tap("not "),
        // End, then the word the test waits for.
        press(0x23, '\0', 0),
        release(0x23, '\0', 0),
        tap(" done"),
    ]
    .concat();

    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let outcome = async {
        let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
        let expected = "Abbé’ one not two done";
        let screen = draft(&mut terminal, &keys)?;
        ensure!(
            screen.contains(expected),
            "expected draft {expected:?} in:\n{screen}"
        );
        submit(&mut terminal, &mut requests, expected)?;
        quit(&mut terminal)
    }
    .await;
    sandbox.release(outcome)
}

// TEMPORARY DIAGNOSTIC: what happens to characters outside the BMP?
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn diagnostic_native_emoji_report() -> Result<()> {
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let outcome = async {
        let (mut terminal, _requests, _server) = launch(&sandbox).await?;
        let mut keys = "text a😀b ".to_owned();
        for unit in ['c' as u32, 0xD83D, 0xDE00, 'd' as u32] {
            for down in [1, 0] {
                keys.push_str(&format!("\x1b[0;0;{unit};{down};0;1_"));
            }
        }
        keys.push_str(" done");
        terminal.send(keys.as_bytes())?;
        frame(&mut terminal, &[" done"])?;
        let screen = terminal.screen();
        let row = screen.lines().find(|line| line.contains("text a"));
        anyhow::bail!("DIAGNOSTIC emoji row {row:?}")
    }
    .await;
    sandbox.release(outcome)
}
