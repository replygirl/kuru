//! Characters typed through the native console reach the draft and the prompt.

use super::{READY, Request, SERIAL, Sandbox, Terminal, frame, launch, next, quit};
use anyhow::{Result, ensure};
use tokio::sync::mpsc;

/// Type `keys` and wait until the console has delivered all of them.
fn draft(terminal: &mut Terminal, keys: &str) -> Result<String> {
    terminal.send(keys.as_bytes())?;
    // Every fixture ends with this word.
    terminal.text(&[" done"], READY)?;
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
    repeated(key, u32::from(unit), down, state, 1)
}

fn repeated(key: u16, unit: u32, down: bool, state: u16, count: u16) -> String {
    format!("\x1b[{key};0;{unit};{};{state};{count}_", u8::from(down))
}

/// Type `keys`, then check the exact draft and the exact submitted prompt.
async fn types_exactly(keys: &str, expected: &str) -> Result<()> {
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let outcome = async {
        let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
        let screen = draft(&mut terminal, keys)?;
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

    types_exactly(&keys, "Abbé’ one not two done").await
}

/// Windows Terminal sends each half of an emoji as a press and a release.
/// The classic console types the same emoji as Alt codes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_emoji_arrive_from_windows_terminal_and_the_classic_console() -> Result<()> {
    let mut keys = "classic 👍 then ".to_owned();
    for unit in "😀".encode_utf16() {
        keys += &repeated(0, unit.into(), true, 0, 1);
        keys += &repeated(0, unit.into(), false, 0, 1);
    }
    keys += " done";
    types_exactly(&keys, "classic 👍 then 😀 done").await
}

/// The console reports a held key as a count, or merges its repeats into one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_held_keys_type_every_reported_press_and_no_more() -> Result<()> {
    const CONTROL_HELD: u16 = 0x08;
    let press = |key, unit, count| repeated(key, u32::from(unit), true, 0, count);
    let release = |key, unit| record(key, unit, false, 0);
    let control = |letter: u8| {
        let (key, unit) = (u16::from(letter), char::from(letter - 64));
        record(key, unit, true, CONTROL_HELD) + &record(key, unit, false, CONTROL_HELD)
    };
    let keys = [
        // One record with a count of three.
        press(0x58, 'x', 3),
        release(0x58, 'x'),
        // Two presses that the console merges, because nothing is between.
        press(0x59, 'y', 1),
        press(0x59, 'y', 1),
        release(0x59, 'y'),
        // Backspace held for two presses removes exactly two characters.
        "keep12".into(),
        press(0x08, '\u{8}', 2),
        release(0x08, '\u{8}'),
        // Control keys still act once: start of line, then end of line.
        control(b'A'),
        "> ".into(),
        control(b'E'),
        " done".into(),
    ]
    .concat();
    types_exactly(&keys, "> xxxyykeep done").await
}

/// An ordinary program in an elevated console may read input but not write it.
/// CI runs elevated, so the fixture starts Kuru one integrity level lower. In
/// an ordinary shell that level cannot write Kuru's data, and this test fails.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_typing_works_where_the_console_refuses_input_writes() -> Result<()> {
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let outcome = async {
        let mode = "app-with-lower-integrity";
        let mut terminal = sandbox.start("lower-integrity", mode, &[], true, "demo", &[])?;
        terminal.frame_text(&["↵ send"], sandbox.startup)?;
        // Release each key only once its press shows, as a person does. A
        // press with nothing queued behind it is what Kuru has to mark.
        for (index, (key, unit)) in [(0x4F, 'o'), (0x4B, 'k')].into_iter().enumerate() {
            terminal.send(record(key, unit, true, 0).as_bytes())?;
            terminal.text(&[&format!("› {}", &"ok"[..=index])], READY)?;
            terminal.send(record(key, unit, false, 0).as_bytes())?;
        }
        terminal.send(b"\x03")?;
        super::finish(&mut terminal)
    }
    .await;
    sandbox.release(outcome)
}

/// crossterm has no paste event on Windows. A terminal that marks a paste
/// still gets its text typed, without the marks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_marked_paste_types_only_its_text() -> Result<()> {
    let keys = "typed \x1b[200~pasted we’d\x1b[201~ done";
    types_exactly(keys, "typed pasted we’d done").await
}
