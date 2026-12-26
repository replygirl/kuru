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
//! - The console stores a held key as one press with a count, which crossterm
//!   ignores. No crossterm change covers this.
//!
//! Remove the first two rules once Kuru pins a crossterm release that contains
//! both pull requests. The count must stay until crossterm reports it.

use std::{
    fs::File,
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ACCESS_DENIED, WAIT_OBJECT_0},
    System::{
        Console::{
            INPUT_RECORD, KEY_EVENT, MENU_EVENT, PeekConsoleInputW, ReadConsoleInputW,
            WriteConsoleInputW,
        },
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
    /// How many presses this record stands for. Never zero.
    pub presses: u16,
}

/// This process's console input. It must have no other reader.
pub struct ConsoleInput {
    input: OwnedHandle,
    stop: OwnedHandle,
}

impl ConsoleInput {
    pub fn open() -> io::Result<Self> {
        // As crossterm does. Standard input can be this same console without
        // write access, as in `kuru < CONIN$`.
        let input = File::options().read(true).write(true).open("CONIN$")?;
        let input = input.into();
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
        while let Some((mut record, last)) = self.first()? {
            if ignored(&record) {
                self.remove_first()?;
                continue;
            }
            // The console merges a repeat only into the last record. Put an
            // ignored one behind this press, and its count can no longer grow.
            // Where the console refuses that, use the count seen so far. Only
            // a repeat that arrives before the press is read can then be lost.
            let merges = last && key(&record).is_some_and(|key| key.down);
            let marked = merges && self.append_ignored()?;
            if marked {
                record = self.first()?.map_or(record, |(record, _)| record);
            }
            let event = decode()?;
            // Usually the ignored record comes next. If other input arrived
            // before it, a later call removes it.
            if marked && self.first()?.is_some_and(|(next, _)| ignored(&next)) {
                self.remove_first()?;
            }
            if let Some(event) = event {
                let key = key(&record);
                return Ok(Some(Input {
                    event,
                    alt_code: key.as_ref().is_some_and(Key::completes_alt_code),
                    presses: key.map_or(1, |key| key.count.max(1)),
                }));
            }
        }
        Ok(None)
    }

    /// The first waiting record, and whether it is also the last one.
    fn first(&self) -> io::Result<Option<(INPUT_RECORD, bool)>> {
        let mut records = [INPUT_RECORD::default(); 2];
        let mut count = 0;
        // SAFETY: the handle is retained, and two initialized records and the
        // count stay writable for this synchronous call, which never waits.
        let peeked = unsafe {
            PeekConsoleInputW(
                self.input.as_raw_handle(),
                records.as_mut_ptr(),
                2,
                &mut count,
            )
        };
        succeeded(peeked != 0)?;
        Ok((count > 0).then_some((records[0], count == 1)))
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

    /// Returns false if this process may not write console input. The console
    /// host refuses clients with a restricted token or a lower integrity level.
    fn append_ignored(&self) -> io::Result<bool> {
        let mut count = 0;
        let record = INPUT_RECORD {
            EventType: MENU_EVENT as u16,
            ..Default::default()
        };
        // SAFETY: one initialized record and the count outlive the call.
        let written =
            unsafe { WriteConsoleInputW(self.input.as_raw_handle(), &record, 1, &mut count) };
        match succeeded(written != 0) {
            Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) => Ok(false),
            result => result.map(|()| true),
        }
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
    count: u16,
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
            count: key.wRepeatCount,
            unit,
        }
    })
}

/// Windows documents menu records as ones that applications should ignore.
fn ignored(record: &INPUT_RECORD) -> bool {
    u32::from(record.EventType) == MENU_EVENT
        || key(record).is_some_and(|key| key.releases_half_a_character())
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
    let queue = |code, down, count, unit| {
        let record = KEY_EVENT_RECORD {
            bKeyDown: i32::from(down),
            wRepeatCount: count,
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
        let (record, _) = console.first()?.ok_or_else(|| {
            io::Error::new(io::ErrorKind::UnexpectedEof, "no console record to decode")
        })?;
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
        queue(code, down, 1, unit)?;
        let expected = Input {
            event: (KEY_EVENT, Some((down, unit))),
            alt_code,
            presses: 1,
        };
        assert_eq!(console.read(decode)?, Some(expected));
        assert!(console.first()?.is_none(), "a record was left behind");
    }

    // Halves are released between other input, which keeps its order.
    queue(0, true, 1, HIGH)?;
    queue(0, false, 1, HIGH)?;
    inject_focus(true)?;
    queue(0, true, 1, LOW)?;
    queue(0, false, 1, LOW)?;
    inject_mouse(TestMouse::ScrollUp, 1, 1)?;
    let mut order = Vec::new();
    while let Some(input) = console.read(decode)? {
        assert_eq!((input.alt_code, input.presses), (false, 1));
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

    // A repeat that arrives while its press is read stays a separate press.
    let held = || queue(0x58, true, 1, 'x' as u16);
    queue(0x58, true, 3, 'x' as u16)?;
    let mut presses = Vec::new();
    let mut late = Some(());
    while let Some(input) = console.read(|| {
        if late.take().is_some() {
            held()?;
        }
        decode()
    })? {
        presses.push(input.presses);
    }
    assert_eq!(presses, [3, 1]);
    // The same two presses merge when nothing separates them.
    held()?;
    held()?;
    assert_eq!(console.read(decode)?.map(|input| input.presses), Some(2));
    // A count of zero is still one press, and a record may hold no event.
    queue(0x58, true, 0, 'x' as u16)?;
    assert_eq!(console.read(decode)?.map(|input| input.presses), Some(1));
    held()?;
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
    let resumed = waiting
        .join()
        .map_err(|_| io::Error::other("console wait thread panicked"))??;
    assert!(!resumed, "stop looked like input");
    inject_focus(true)?;
    assert!(!console.wait()?, "input restarted a stopped wait");
    console.remove_first()
}

/// A console client may be refused input writes. Only fixtures use the rest of
/// this file, each in its own disposable process.
#[cfg(feature = "test-support")]
const HELD_PRESSES: u16 = 3;

/// Leave a held key as the last record of this process's private console.
#[cfg(feature = "test-support")]
pub fn queue_held_key_fixture() -> io::Result<()> {
    use windows_sys::Win32::System::Console::{
        INPUT_RECORD_0, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0,
    };
    let key = KEY_EVENT_RECORD {
        bKeyDown: 1,
        wRepeatCount: HELD_PRESSES,
        wVirtualKeyCode: 0x58,
        wVirtualScanCode: 0,
        uChar: KEY_EVENT_RECORD_0 {
            UnicodeChar: 'x' as u16,
        },
        dwControlKeyState: 0,
    };
    let input = std::fs::File::options()
        .read(true)
        .write(true)
        .open("CONIN$")?;
    super::console::queue_input(
        &input.into(),
        INPUT_RECORD {
            EventType: KEY_EVENT as u16,
            Event: INPUT_RECORD_0 { KeyEvent: key },
        },
    )
}

/// Read that key after checking that `refused` describes this process.
#[cfg(feature = "test-support")]
pub fn read_held_key_fixture(refused: impl FnOnce() -> io::Result<OwnedHandle>) -> io::Result<()> {
    let write = refused().and_then(|input| {
        super::console::queue_input(
            &input,
            INPUT_RECORD {
                EventType: MENU_EVENT as u16,
                ..Default::default()
            },
        )
    });
    assert_eq!(
        write.err().map(|error| error.kind()),
        Some(io::ErrorKind::PermissionDenied),
        "this console accepted the write that the fixture needs refused"
    );
    let console = ConsoleInput::open()?;
    let input = console.read(|| console.remove_first().map(Some))?;
    assert_eq!(input.map(|input| input.presses), Some(HELD_PRESSES));
    assert!(console.first()?.is_none(), "a record was left behind");
    Ok(())
}

/// Give this process, and any child it starts, a lower integrity level than
/// the console host that already serves it.
#[cfg(feature = "test-support")]
pub fn lower_fixture_integrity() -> io::Result<()> {
    use windows_sys::Win32::{
        Security::{
            GetSidSubAuthority, GetTokenInformation, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
            TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
        },
        System::{
            SystemServices::{
                SECURITY_MANDATORY_HIGH_RID, SECURITY_MANDATORY_LOW_RID,
                SECURITY_MANDATORY_MEDIUM_RID,
            },
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    };
    let mut token = ptr::null_mut();
    // SAFETY: the process pseudo-handle is borrowed and the token is an out slot.
    let opened = unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY | TOKEN_ADJUST_DEFAULT,
            &mut token,
        )
    };
    succeeded(opened != 0)?;
    // SAFETY: successful opening transfers one owned handle.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    // usize storage aligns the label, and its one-part SID fits well inside.
    let (mut label, mut bytes) = ([0_usize; 16], 0);
    // SAFETY: the token is retained and the buffer has the declared size.
    let read = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            label.as_mut_ptr().cast(),
            size_of_val(&label) as u32,
            &mut bytes,
        )
    };
    succeeded(read != 0)?;
    // SAFETY: the successful query wrote a label whose SID lies in the live
    // buffer. An integrity SID always has exactly one sub-authority.
    unsafe {
        let sid = (*label.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let level = GetSidSubAuthority(sid, 0);
        *level = if *level >= SECURITY_MANDATORY_HIGH_RID as u32 {
            SECURITY_MANDATORY_MEDIUM_RID as u32
        } else {
            SECURITY_MANDATORY_LOW_RID as u32
        };
    }
    // SAFETY: the token and the edited label stay live for the call.
    succeeded(
        unsafe {
            SetTokenInformation(
                token.as_raw_handle(),
                TokenIntegrityLevel,
                label.as_ptr().cast(),
                bytes,
            )
        } != 0,
    )
}
