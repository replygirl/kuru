//! A look at the next console record before crossterm reads it.
//!
//! The console delivers a character that the keyboard layout cannot type as
//! an Alt code, which carries it only on the release of the Alt key.
//! crossterm 0.29.0 reports that as an ordinary key release, and its event no
//! longer says which key was released.
//!
//! Remove this module once Kuru pins a crossterm release that contains its
//! pull request 1186, which reports these characters as presses.

use super::{console::stream, process::StandardStream};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    System::{
        Console::{INPUT_RECORD, KEY_EVENT, PeekConsoleInputW},
        Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects},
    },
};

const VK_MENU: u16 = 0x12;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NextRecord {
    /// No input is waiting.
    Empty,
    /// The Alt key was released and completed a printable character.
    AltCode,
    Other,
}

/// This process's console input. Nothing here removes a record from it.
pub struct ConsoleInput {
    input: OwnedHandle,
    stop: OwnedHandle,
}

impl ConsoleInput {
    pub fn open() -> io::Result<Self> {
        let input = stream(StandardStream::Input)?;
        // SAFETY: an unnamed, non-inheritable event that stays set once set.
        let stop = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        succeeded(!stop.is_null())?;
        // SAFETY: successful creation transfers one owned handle.
        let stop = unsafe { OwnedHandle::from_raw_handle(stop) };
        Ok(Self { input, stop })
    }

    /// Classify the next record without blocking or removing it.
    pub fn peek(&self) -> io::Result<NextRecord> {
        let mut record = INPUT_RECORD::default();
        let mut count = 0;
        // SAFETY: the handle is retained, and one initialized record and the
        // count stay writable for this synchronous call.
        let peeked =
            unsafe { PeekConsoleInputW(self.input.as_raw_handle(), &mut record, 1, &mut count) };
        succeeded(peeked != 0)?;
        Ok(match count {
            0 => NextRecord::Empty,
            _ if completes_alt_code(&record) => NextRecord::AltCode,
            _ => NextRecord::Other,
        })
    }

    /// Block until input is waiting, or return false once `stop` was called.
    pub fn wait(&self) -> io::Result<bool> {
        let handles = [self.stop.as_raw_handle(), self.input.as_raw_handle()];
        // SAFETY: both handles are retained for the whole wait.
        let signalled = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
        succeeded((WAIT_OBJECT_0..=WAIT_OBJECT_0 + 1).contains(&signalled))?;
        Ok(signalled != WAIT_OBJECT_0)
    }

    /// End the current wait and every later one.
    pub fn stop(&self) -> io::Result<()> {
        // SAFETY: the event handle is retained.
        succeeded(unsafe { SetEvent(self.stop.as_raw_handle()) } != 0)
    }
}

fn succeeded(result: bool) -> io::Result<()> {
    result.then_some(()).ok_or_else(io::Error::last_os_error)
}

/// Half of a surrogate pair is not a character. crossterm joins both halves
/// and already reports the result as a press.
fn completes_alt_code(record: &INPUT_RECORD) -> bool {
    if u32::from(record.EventType) != KEY_EVENT {
        return false;
    }
    // SAFETY: the checked tag selects the key variant. Every bit pattern is
    // valid for its integers, including the UTF-16 member of the character.
    let (key, unit) = unsafe {
        let key = record.Event.KeyEvent;
        (key, key.uChar.UnicodeChar)
    };
    key.wVirtualKeyCode == VK_MENU
        && key.bKeyDown == 0
        && char::from_u32(unit.into()).is_some_and(|character| !character.is_control())
}

/// Called by the native console fixture, which owns a private console.
#[cfg(feature = "test-support")]
pub(super) fn verify_fixture() -> io::Result<()> {
    use super::console::{inject_focus, queue_input};
    use std::sync::Arc;
    use windows_sys::Win32::System::Console::{
        FlushConsoleInputBuffer, INPUT_RECORD_0, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0,
    };

    const DEAD_KEY: u16 = 0xDD;
    let console = Arc::new(ConsoleInput::open()?);
    let clear = || {
        // SAFETY: the fixture is the only reader of its private console.
        succeeded(unsafe { FlushConsoleInputBuffer(console.input.as_raw_handle()) } != 0)
    };
    let queue = |key, down, unit| {
        let record = KEY_EVENT_RECORD {
            bKeyDown: i32::from(down),
            wRepeatCount: 1,
            wVirtualKeyCode: key,
            wVirtualScanCode: 0,
            uChar: KEY_EVENT_RECORD_0 { UnicodeChar: unit },
            dwControlKeyState: 0,
        };
        queue_input(
            &console.input,
            INPUT_RECORD {
                EventType: KEY_EVENT as u16,
                Event: INPUT_RECORD_0 { KeyEvent: record },
            },
        )
    };

    clear()?;
    assert_eq!(console.peek()?, NextRecord::Empty);
    for (key, down, unit, expected) in [
        (VK_MENU, false, '’' as u16, NextRecord::AltCode),
        (VK_MENU, false, 0, NextRecord::Other),
        (VK_MENU, false, 0x1b, NextRecord::Other),
        (VK_MENU, false, 0xD83D, NextRecord::Other),
        (VK_MENU, true, 0, NextRecord::Other),
        (DEAD_KEY, false, '´' as u16, NextRecord::Other),
    ] {
        queue(key, down, unit)?;
        // Looking twice shows that the record stays in place.
        assert_eq!([console.peek()?, console.peek()?], [expected; 2]);
        clear()?;
    }
    inject_focus(true)?;
    assert_eq!(console.peek()?, NextRecord::Other);
    assert!(console.wait()?, "waiting input did not end the wait");
    clear()?;

    let waiting = std::thread::spawn({
        let console = Arc::clone(&console);
        move || console.wait()
    });
    console.stop()?;
    assert!(!waiting.join().unwrap()?, "stop looked like input");
    inject_focus(true)?;
    assert!(!console.wait()?, "input restarted a stopped wait");
    clear()
}
