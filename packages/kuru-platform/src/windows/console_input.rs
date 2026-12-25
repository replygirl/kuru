//! Console records that crossterm 0.29.0 does not report faithfully.
//!
//! Each call here looks at the next record, lets crossterm read that one
//! record, and adds what its event leaves out:
//!
//! - The console delivers a character that the keyboard layout cannot type as
//!   an Alt code, on the release of the Alt key. crossterm reports an ordinary
//!   key release (its issue 1185, fixed by pull request 1186).
//! - Windows Terminal sends both halves of an emoji as a press and a release.
//!   crossterm pairs each half with its own release and drops the emoji (its
//!   issue 1072, fixed by pull request 1073).
//!
//! Remove this module once Kuru pins a crossterm release that contains both
//! pull requests.

use super::{console::stream, process::StandardStream};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    System::{
        Console::{INPUT_RECORD, KEY_EVENT, PeekConsoleInputW, ReadConsoleInputW},
        Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects},
    },
};

const VK_MENU: u16 = 0x12;

/// One decoded record, with what the decoder could not say about it.
#[derive(Debug, Eq, PartialEq)]
pub struct Input<E> {
    pub event: E,
    /// The Alt key was released and completed a printable character.
    pub alt_code: bool,
}

/// This process's console input. It must have no other reader.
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

    /// Return the next event without waiting, or `None` if no input is left.
    ///
    /// `decode` must read exactly one record from this console and may find no
    /// event in it. Records stay in order, because each step handles only the
    /// first one and nothing else reads them.
    pub fn read<E>(
        &self,
        mut decode: impl FnMut() -> io::Result<Option<E>>,
    ) -> io::Result<Option<Input<E>>> {
        while let Some(record) = self.first()? {
            if ignored(&record) {
                self.remove_first()?;
                continue;
            }
            let event = decode()?;
            if let Some(event) = event {
                return Ok(Some(Input {
                    event,
                    alt_code: key(&record).is_some_and(|key| key.completes_alt_code()),
                }));
            }
        }
        Ok(None)
    }

    /// The first waiting record.
    fn first(&self) -> io::Result<Option<INPUT_RECORD>> {
        let (mut record, mut count) = (INPUT_RECORD::default(), 0);
        // SAFETY: the handle is retained, and one initialized record and the
        // count stay writable for this synchronous call, which never waits.
        let peeked =
            unsafe { PeekConsoleInputW(self.input.as_raw_handle(), &mut record, 1, &mut count) };
        succeeded(peeked != 0)?;
        Ok((count > 0).then_some(record))
    }

    /// Only call this after `first` found a record, so that it cannot wait.
    fn remove_first(&self) -> io::Result<()> {
        let (mut record, mut count) = (INPUT_RECORD::default(), 0);
        // SAFETY: as in `first`, with room for the single record requested.
        succeeded(
            unsafe { ReadConsoleInputW(self.input.as_raw_handle(), &mut record, 1, &mut count) }
                != 0,
        )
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

struct Key {
    code: u16,
    down: bool,
    unit: u16,
}

impl Key {
    /// Half of an emoji is not a character. crossterm joins both halves of an
    /// Alt code and already reports the result as a press.
    fn completes_alt_code(&self) -> bool {
        self.code == VK_MENU
            && !self.down
            && char::from_u32(self.unit.into()).is_some_and(|character| !character.is_control())
    }

    /// An Alt code is the exception: only its release carries the half.
    fn releases_half_a_character(&self) -> bool {
        self.code != VK_MENU && !self.down && (0xD800..=0xDFFF).contains(&self.unit)
    }
}

fn key(record: &INPUT_RECORD) -> Option<Key> {
    (u32::from(record.EventType) == KEY_EVENT).then(|| {
        // SAFETY: the checked tag selects the key variant. Every bit pattern
        // is valid for its integers, including the UTF-16 member.
        let (key, unit) = unsafe {
            let key = record.Event.KeyEvent;
            (key, key.uChar.UnicodeChar)
        };
        Key {
            code: key.wVirtualKeyCode,
            down: key.bKeyDown != 0,
            unit,
        }
    })
}

fn ignored(record: &INPUT_RECORD) -> bool {
    key(record).is_some_and(|key| key.releases_half_a_character())
}

/// Called by the native console fixture, which owns a private console.
#[cfg(feature = "test-support")]
pub(super) fn verify_fixture() -> io::Result<()> {
    use super::console::{TestMouse, inject_focus, inject_mouse, queue_input};
    use std::sync::Arc;
    use windows_sys::Win32::System::Console::{
        FOCUS_EVENT, INPUT_RECORD_0, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, MOUSE_EVENT,
    };

    const DEAD_KEY: u16 = 0xDD;
    const HIGH: u16 = 0xD83D;
    const LOW: u16 = 0xDE00;
    let console = Arc::new(ConsoleInput::open()?);
    let queue = |code, down, unit| {
        let record = KEY_EVENT_RECORD {
            bKeyDown: i32::from(down),
            wRepeatCount: 1,
            wVirtualKeyCode: code,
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
    // Stands in for crossterm: it takes one record and reports it in full.
    let decode = || {
        let record = console.first()?.expect("a record to decode");
        console.remove_first()?;
        let key = key(&record).map(|key| (key.down, key.unit));
        Ok(Some((u32::from(record.EventType), key)))
    };
    while console.first()?.is_some() {
        console.remove_first()?;
    }
    assert_eq!(console.read(decode)?, None);

    for (code, down, unit, alt_code) in [
        (VK_MENU, false, '’' as u16, true),
        (VK_MENU, false, 0, false),
        (VK_MENU, false, 0x1b, false),
        (VK_MENU, false, HIGH, false),
        (VK_MENU, true, 0, false),
        (DEAD_KEY, false, '´' as u16, false),
    ] {
        queue(code, down, unit)?;
        let expected = Input {
            event: (KEY_EVENT, Some((down, unit))),
            alt_code,
        };
        assert_eq!(console.read(decode)?, Some(expected));
        assert!(console.first()?.is_none(), "a record was left behind");
    }

    // Halves are released between other input, which keeps its order.
    queue(0, true, HIGH)?;
    queue(0, false, HIGH)?;
    inject_focus(true)?;
    queue(0, true, LOW)?;
    queue(0, false, LOW)?;
    inject_mouse(TestMouse::ScrollUp, 1, 1)?;
    let mut order = Vec::new();
    while let Some(input) = console.read(decode)? {
        assert!(!input.alt_code);
        order.push(input.event);
    }
    assert_eq!(
        order,
        [
            (KEY_EVENT, Some((true, HIGH))),
            (FOCUS_EVENT, None),
            (KEY_EVENT, Some((true, LOW))),
            (MOUSE_EVENT, None),
        ]
    );

    // A record may hold no event.
    inject_focus(true)?;
    assert_eq!(console.read(|| decode().map(|_| None::<()>))?, None);
    assert!(console.first()?.is_none(), "a record was left behind");

    inject_focus(true)?;
    assert!(console.wait()?, "waiting input did not end the wait");
    console.remove_first()?;
    let waiting = std::thread::spawn({
        let console = Arc::clone(&console);
        move || console.wait()
    });
    console.stop()?;
    assert!(!waiting.join().unwrap()?, "stop looked like input");
    inject_focus(true)?;
    assert!(!console.wait()?, "input restarted a stopped wait");
    console.remove_first()
}
