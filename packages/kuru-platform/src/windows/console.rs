//! Retained console state. Raw-mode helpers may otherwise restore defaults
//! instead of the caller's actual modes. See Microsoft's Get/SetConsoleMode.

use super::process::{StandardStream, Stdio, inherited_stdio};
use std::{
    io,
    os::windows::io::{AsRawHandle, OwnedHandle},
};
use windows_sys::Win32::System::Console::{
    CONSOLE_SCREEN_BUFFER_INFOEX, GetConsoleMode, GetConsoleScreenBufferInfoEx, SetConsoleMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleModes {
    pub input: u32,
    pub output: u32,
}

/// Both buffers are captured before any mode mutation. Handles retain the
/// original buffers even while a terminal changes its active screen buffer.
pub struct ConsoleModeGuard {
    input: OwnedHandle,
    output: OwnedHandle,
    original: ConsoleModes,
}

fn stream(channel: StandardStream) -> io::Result<OwnedHandle> {
    match inherited_stdio(channel)? {
        Stdio::Handle(handle) => Ok(handle),
        _ => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "standard console handle is unavailable",
        )),
    }
}

fn mode(handle: &OwnedHandle) -> io::Result<u32> {
    let mut value = 0;
    // SAFETY: handle is retained, and value is a valid writable DWORD.
    if unsafe { GetConsoleMode(handle.as_raw_handle(), &mut value) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(value)
}

/// Retain the exact previous console title, including native UTF-16 that
/// cannot round-trip through a Rust string. Only the console sees this value.
pub struct ConsoleTitle {
    original: Option<Vec<u16>>,
}

impl ConsoleTitle {
    pub fn capture() -> io::Result<Self> {
        Ok(Self {
            original: Some(console_title(TITLE_CAP as u32)?),
        })
    }

    pub fn set(&self, title: &str) -> io::Result<()> {
        if self.original.is_none()
            || title.len() >= TITLE_CAP
            || title.chars().any(char::is_control)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid console title or released guard",
            ));
        }
        let title = title.encode_utf16().chain([0]).collect::<Vec<_>>();
        set_console_title(&title)
    }

    /// Retain ownership after a failure so the outer guard or Drop can retry.
    pub fn restore(&mut self) -> io::Result<()> {
        if let Some(original) = self.original.as_deref() {
            set_console_title(original)?;
            self.original = None;
        }
        Ok(())
    }
}

impl Drop for ConsoleTitle {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

// SetConsoleTitleW accepts fewer than 64 KiB. Skip a truncated title
// instead of attempting to restore a prefix or a guessed default.
const TITLE_CAP: usize = 32 * 1024;

fn console_title(capacity: u32) -> io::Result<Vec<u16>> {
    use windows_sys::Win32::{
        Foundation::{ERROR_SUCCESS, SetLastError},
        System::Console::GetConsoleTitleW,
    };

    let mut raw = vec![u16::MAX; capacity as usize];
    // SAFETY: raw holds capacity writable UTF-16 code units. Last error is
    // per thread. An empty title can legitimately return zero.
    let len = unsafe {
        SetLastError(ERROR_SUCCESS);
        GetConsoleTitleW(raw.as_mut_ptr(), capacity) as usize
    };
    if len == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(0) {
            return Err(error);
        }
    }
    if len >= raw.len().saturating_sub(1) || raw[len] != 0 || raw[..len].contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incomplete console title",
        ));
    }
    raw.truncate(len + 1);
    Ok(raw)
}

fn set_console_title(raw: &[u16]) -> io::Result<()> {
    use windows_sys::Win32::System::Console::SetConsoleTitleW;
    if raw.last() != Some(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unterminated console title",
        ));
    }
    // SAFETY: raw ends with a NUL and remains alive for the native call.
    if unsafe { SetConsoleTitleW(raw.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[test]
fn rejects_unterminated_console_titles_before_any_native_call() {
    for raw in [&[][..], &[97][..]] {
        assert_eq!(
            set_console_title(raw).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}

/// Compare with a fixture sentinel without disclosing the previous title.
#[cfg(feature = "test-support")]
pub fn title_matches(expected: &str) -> io::Result<bool> {
    Ok(console_title(TITLE_CAP as u32)?
        .into_iter()
        .eq(expected.encode_utf16().chain([0])))
}

#[cfg(feature = "test-support")]
pub fn title_starts_with(prefix: &str) -> io::Result<bool> {
    Ok(console_title(TITLE_CAP as u32)?.starts_with(&prefix.encode_utf16().collect::<Vec<_>>()))
}

/// A human CLI stream may emit ANSI only if that exact inherited console
/// output stream already has VT processing enabled. This does not change modes.
pub fn virtual_terminal_output_enabled(channel: StandardStream) -> bool {
    use windows_sys::Win32::System::Console::{
        ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    };
    let channel = match channel {
        StandardStream::Input => return false,
        output => output,
    };
    let Ok(handle) = stream(channel) else {
        return false;
    };
    let required = ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
    mode(&handle).is_ok_and(|bits| bits & required == required)
}

fn set(handle: &OwnedHandle, value: u32) -> io::Result<()> {
    // SAFETY: retained console handle; the OS validates supported mode bits.
    if unsafe { SetConsoleMode(handle.as_raw_handle(), value) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl ConsoleModeGuard {
    pub fn capture() -> io::Result<Self> {
        let input = stream(StandardStream::Input)?;
        let output = stream(StandardStream::Output)?;
        Self::from_handles(input, output)
    }

    /// Prompts on stderr can run with redirected stdout. Retain only the
    /// console streams the prompt actually uses.
    pub fn capture_for_stderr() -> io::Result<Self> {
        Self::from_handles(
            stream(StandardStream::Input)?,
            stream(StandardStream::Error)?,
        )
    }

    fn from_handles(input: OwnedHandle, output: OwnedHandle) -> io::Result<Self> {
        let original = ConsoleModes {
            input: mode(&input)?,
            output: mode(&output)?,
        };
        Ok(Self {
            input,
            output,
            original,
        })
    }

    pub fn original(&self) -> ConsoleModes {
        self.original
    }

    pub(super) fn discard_input(&self) -> io::Result<()> {
        use windows_sys::Win32::System::Console::FlushConsoleInputBuffer;
        // SAFETY: this is the retained input buffer after the attached Job exited.
        if unsafe { FlushConsoleInputBuffer(self.input.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn buffer_info(&self) -> io::Result<CONSOLE_SCREEN_BUFFER_INFOEX> {
        let mut info = CONSOLE_SCREEN_BUFFER_INFOEX {
            cbSize: size_of::<CONSOLE_SCREEN_BUFFER_INFOEX>() as u32,
            ..Default::default()
        };
        // SAFETY: self retains the console handle and info is writable
        // initialized storage with the size required by the console API.
        if unsafe { GetConsoleScreenBufferInfoEx(self.output.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info)
    }

    /// Read the background attribute and its RGB value from the same held
    /// screen buffer. Unsupported consoles can omit this optional information.
    pub fn background_rgb(&self) -> io::Result<[u8; 3]> {
        let info = self.buffer_info()?;
        let index = usize::from((info.wAttributes >> 4) & 15);
        let [red, green, blue, _] = info.ColorTable[index].to_le_bytes();
        Ok([red, green, blue])
    }

    pub fn current(&self) -> io::Result<ConsoleModes> {
        Ok(ConsoleModes {
            input: mode(&self.input)?,
            output: mode(&self.output)?,
        })
    }

    /// Explicit on every session: crossterm caches its ANSI support probe, so
    /// a subsequent session cannot rely on that probe re-enabling output mode.
    pub fn enable_virtual_terminal_output(&self) -> io::Result<()> {
        use windows_sys::Win32::System::Console::{
            ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        };
        set(
            &self.output,
            mode(&self.output)? | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        )
    }

    /// Hand selection to the console without restoring line input or changing
    /// resize reporting. Quick Edit requires ENABLE_EXTENDED_FLAGS, even when
    /// the pre-session console did not enable Quick Edit.
    pub fn release_mouse(&self) -> io::Result<()> {
        use windows_sys::Win32::System::Console::{
            ENABLE_EXTENDED_FLAGS, ENABLE_MOUSE_INPUT, ENABLE_QUICK_EDIT_MODE,
        };
        let released = (mode(&self.input)? | ENABLE_EXTENDED_FLAGS | ENABLE_QUICK_EDIT_MODE)
            & !ENABLE_MOUSE_INPUT;
        set(&self.input, released)
    }

    /// Attempt both restorations even if one fails; retain handles for retry.
    pub fn restore(&mut self) -> io::Result<()> {
        let input = set(&self.input, self.original.input);
        let output = set(&self.output, self.original.output);
        input?;
        output?;
        Ok(())
    }
}

impl Drop for ConsoleModeGuard {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

/// Test-facing native records: VT focus sequences do not exercise ReadConsoleInput.
#[cfg(feature = "test-support")]
pub fn inject_focus(focused: bool) -> io::Result<()> {
    use windows_sys::Win32::System::Console::{
        FOCUS_EVENT, FOCUS_EVENT_RECORD, INPUT_RECORD, INPUT_RECORD_0,
    };
    let record = INPUT_RECORD {
        EventType: FOCUS_EVENT as u16,
        Event: INPUT_RECORD_0 {
            FocusEvent: FOCUS_EVENT_RECORD {
                bSetFocus: i32::from(focused),
            },
        },
    };
    queue_input(&stream(StandardStream::Input)?, record)
}

#[cfg(feature = "test-support")]
pub enum TestMouse {
    Click,
    ScrollUp,
    ScrollDown,
}

/// Inject native records into the same input buffer as the ConPTY child.
/// The fixture's alternate buffer starts at (0, 0). A wheel notch is a signed
/// 120 in the high word, per Microsoft's MOUSE_EVENT_RECORD contract.
#[cfg(feature = "test-support")]
pub fn inject_mouse(event: TestMouse, column: i16, row: i16) -> io::Result<()> {
    use windows_sys::Win32::System::Console::{
        COORD, FROM_LEFT_1ST_BUTTON_PRESSED, INPUT_RECORD, INPUT_RECORD_0, MOUSE_EVENT,
        MOUSE_EVENT_RECORD, MOUSE_WHEELED,
    };
    let input = stream(StandardStream::Input)?;
    let send = |state, flags| {
        queue_input(
            &input,
            INPUT_RECORD {
                EventType: MOUSE_EVENT as u16,
                Event: INPUT_RECORD_0 {
                    MouseEvent: MOUSE_EVENT_RECORD {
                        dwMousePosition: COORD { X: column, Y: row },
                        dwButtonState: state,
                        dwControlKeyState: 0,
                        dwEventFlags: flags,
                    },
                },
            },
        )
    };
    match event {
        TestMouse::Click => {
            send(FROM_LEFT_1ST_BUTTON_PRESSED, 0)?;
            send(0, 0)
        }
        TestMouse::ScrollUp => send(120 << 16, MOUSE_WHEELED),
        TestMouse::ScrollDown => send((-120_i32 as u32) << 16, MOUSE_WHEELED),
    }
}

#[cfg(feature = "test-support")]
pub(super) fn queue_input(
    input: &OwnedHandle,
    record: windows_sys::Win32::System::Console::INPUT_RECORD,
) -> io::Result<()> {
    use windows_sys::Win32::System::Console::WriteConsoleInputW;
    let mut written = 0;
    // SAFETY: one fully initialized matching union variant and a valid count
    // pointer remain alive until the synchronous console call completes.
    if unsafe { WriteConsoleInputW(input.as_raw_handle(), &record, 1, &mut written) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if written != 1 {
        return Err(io::Error::other("input record was not queued"));
    }
    Ok(())
}

/// Called only by the native platform fixture, through explicit standard
/// handles inherited from its isolated hidden-console owner. It verifies
/// actual restore/Drop and native record contents
/// without requiring the CI host itself to have terminal standard handles.
#[cfg(feature = "test-support")]
#[allow(
    clippy::unwrap_used,
    reason = "the private console fixture asserts exact outcomes after mode restoration"
)]
pub fn verify_private_console_fixture() -> io::Result<()> {
    use std::fs::OpenOptions;
    use windows_sys::Win32::{
        Foundation::HANDLE,
        System::Console::{
            ENABLE_ECHO_INPUT, ENABLE_EXTENDED_FLAGS, ENABLE_INSERT_MODE, ENABLE_LINE_INPUT,
            ENABLE_MOUSE_INPUT, ENABLE_QUICK_EDIT_MODE, ENABLE_WINDOW_INPUT,
            ENABLE_WRAP_AT_EOL_OUTPUT, FOCUS_EVENT, FROM_LEFT_1ST_BUTTON_PRESSED,
            FlushConsoleInputBuffer, GetStdHandle, INPUT_RECORD, MOUSE_EVENT, MOUSE_WHEELED,
            PeekConsoleInputW, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
            SetConsoleTextAttribute, SetStdHandle,
        },
    };
    // Standard slots are borrowed process-owned handles. Retain a private
    // duplicate while changing each slot, and restore its exact original value
    // even if an observation unwinds. Only this isolated fixture mutates them.
    struct RestoreStandardHandle {
        channel: u32,
        original: HANDLE,
        _retained: OwnedHandle,
        restore_on_drop: bool,
    }
    impl Drop for RestoreStandardHandle {
        fn drop(&mut self) {
            if self.restore_on_drop {
                // SAFETY: the original process-owned handle was never closed;
                // its private duplicate also retains the same console object.
                let _ = unsafe { SetStdHandle(self.channel, self.original) };
            }
        }
    }
    let input: OwnedHandle = OpenOptions::new()
        .read(true)
        .write(true)
        .open("CONIN$")?
        .into();
    let output: OwnedHandle = OpenOptions::new()
        .read(true)
        .write(true)
        .open("CONOUT$")?
        .into();
    let baseline = configure_test_baseline()?;
    let vt_before = [
        StandardStream::Input,
        StandardStream::Output,
        StandardStream::Error,
    ]
    .map(virtual_terminal_output_enabled);
    let mut guard = ConsoleModeGuard::capture()?;
    let before = guard.original();
    let mut title = ConsoleTitle::capture()?;
    title.set("before · 私")?;
    assert!(console_title(4).is_err());
    {
        let temporary = ConsoleTitle::capture()?;
        temporary.set("during")?;
        assert!(title_matches("during")? && title_starts_with("dur")?);
        assert!(temporary.set("bad\0title").is_err());
    }
    assert!(title_matches("before · 私")?);
    {
        let mut temporary = ConsoleTitle::capture()?;
        temporary.set("")?;
        assert!(title_matches("")?);
        temporary.restore()?;
        assert!(temporary.set("after restore").is_err());
    }
    assert!(title_matches("before · 私")?);
    title.restore()?;
    let background = guard.background_rgb()?;
    let buffer = guard.buffer_info()?;
    let set_attribute = |attributes| {
        // SAFETY: this fixture holds its own hidden console output handle
        // throughout the call and uses the console's native attribute bits.
        if unsafe { SetConsoleTextAttribute(output.as_raw_handle(), attributes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    };
    // Change just the background nibble. The palette may be customized, so
    // use the actual COLORREF value for this index instead of assuming white.
    let probe_attr = buffer.wAttributes ^ 0xf0;
    let index = usize::from((probe_attr >> 4) & 15);
    let expected_rgb = buffer.ColorTable[index].to_le_bytes();
    set_attribute(probe_attr)?;
    let sampled_rgb = guard.background_rgb();
    set_attribute(buffer.wAttributes)?;
    let restored_attr = guard.buffer_info()?.wAttributes;
    guard.enable_virtual_terminal_output()?;
    let vt_enabled = [
        StandardStream::Input,
        StandardStream::Output,
        StandardStream::Error,
    ]
    .map(virtual_terminal_output_enabled);
    let mut absent_streams = Vec::new();
    for (index, channel) in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE]
        .into_iter()
        .enumerate()
    {
        let selected = || match channel {
            STD_INPUT_HANDLE => StandardStream::Input,
            STD_OUTPUT_HANDLE => StandardStream::Output,
            _ => StandardStream::Error,
        };
        let retained = stream(selected())?;
        // SAFETY: the slot belongs to this process and has no concurrent users.
        let original = unsafe { GetStdHandle(channel) };
        let mut restoration = RestoreStandardHandle {
            channel,
            original,
            _retained: retained,
            restore_on_drop: true,
        };
        // SAFETY: NULL is a real absent standard stream; it does not close the
        // original handle or construct an invalid owned handle.
        if unsafe { SetStdHandle(channel, std::ptr::null_mut()) } == 0 {
            let error = io::Error::last_os_error();
            drop(restoration);
            return Err(error);
        }
        // Capture every result without propagating errors, asserting, or
        // printing while a standard stream is absent.
        let stdio = inherited_stdio(selected());
        let console = stream(selected());
        let capture = ConsoleModeGuard::capture();
        let vt_absent = virtual_terminal_output_enabled(selected());
        // SAFETY: the unchanged original handle and its duplicate remain live.
        let restored_slot = unsafe { SetStdHandle(channel, original) };
        let restored_slot = if restored_slot == 0 {
            Err(io::Error::last_os_error())
        } else {
            restoration.restore_on_drop = false;
            Ok(())
        };
        drop(restoration);
        restored_slot?;
        // A missing stderr does not prevent input/output capture. Restore and
        // drop that successful temporary guard before the original mode guard.
        let capture = match capture {
            Ok(mut captured) => captured.restore(),
            Err(error) => Err(error),
        };
        let vt_restored = virtual_terminal_output_enabled(selected());
        absent_streams.push((
            index,
            stdio,
            console.map(drop),
            capture,
            vt_absent,
            vt_restored,
        ));
    }
    set(&input, before.input ^ ENABLE_INSERT_MODE)?;
    set(&output, before.output ^ ENABLE_WRAP_AT_EOL_OUTPUT)?;
    let changed = guard.current()?;
    // Release must keep raw input and resize events until full restoration.
    let captured =
        (changed.input | ENABLE_EXTENDED_FLAGS | ENABLE_MOUSE_INPUT | ENABLE_WINDOW_INPUT)
            & !(ENABLE_ECHO_INPUT | ENABLE_LINE_INPUT | ENABLE_QUICK_EDIT_MODE);
    set(&input, captured)?;
    let capturing = guard.current()?;
    guard.release_mouse()?;
    let released = guard.current()?;
    let current_background = guard.background_rgb()?;
    guard.restore()?;
    let restored = guard.current()?;
    set(&input, before.input ^ ENABLE_INSERT_MODE)?;
    guard.enable_virtual_terminal_output()?;
    drop(guard);
    let after_drop = ConsoleModes {
        input: mode(&input)?,
        output: mode(&output)?,
    };
    // SAFETY: this fixture owns its console input and has no concurrent reader.
    if unsafe { FlushConsoleInputBuffer(input.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    inject_focus(false)?;
    inject_focus(true)?;
    inject_mouse(TestMouse::Click, 9, 3)?;
    inject_mouse(TestMouse::ScrollUp, 12, 4)?;
    inject_mouse(TestMouse::ScrollDown, 8, 5)?;
    let mut records = [INPUT_RECORD::default(); 6];
    let mut count = 0;
    // SAFETY: six initialized writable records and count are retained. Peek is
    // nonblocking and cannot consume another application's input buffer.
    if unsafe {
        PeekConsoleInputW(
            input.as_raw_handle(),
            records.as_mut_ptr(),
            records.len() as u32,
            &mut count,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // All observations are asserted after native mode restoration. Keep true
    // native API failures above; a fixture mismatch is an assertion with its
    // exact observed values, not a synthetic filesystem-style error.
    assert_eq!(vt_before, [false; 3], "baseline VT admission");
    assert_eq!(before, baseline, "captured console modes");
    assert_eq!(
        sampled_rgb?,
        expected_rgb[..3],
        "sampled console background"
    );
    assert_eq!(
        restored_attr, buffer.wAttributes,
        "restored console attributes"
    );
    assert_eq!(
        current_background, background,
        "console modes changed colors"
    );
    assert_eq!(vt_enabled, [false, true, true], "enabled VT admission");
    for (index, stdio, console, capture, vt_absent, vt_restored) in absent_streams {
        assert!(matches!(stdio, Ok(Stdio::Null)), "absent stdio {index}");
        let error = console.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotConnected);
        assert_eq!(error.to_string(), "standard console handle is unavailable");
        if index == 2 {
            capture.unwrap();
        } else {
            let error = capture.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::NotConnected);
            assert_eq!(error.to_string(), "standard console handle is unavailable");
        }
        assert!(!vt_absent, "absent VT admission {index}");
        assert_eq!(
            vt_restored, vt_enabled[index],
            "restored VT admission {index}"
        );
    }
    assert_ne!(changed, before, "console modes did not change");
    assert_eq!(capturing.input, captured);
    assert_eq!(
        released.input,
        (captured | ENABLE_EXTENDED_FLAGS | ENABLE_QUICK_EDIT_MODE) & !ENABLE_MOUSE_INPUT
    );
    assert_eq!(released.output, changed.output);
    assert_eq!(restored, before, "explicit console restoration");
    assert_eq!(after_drop, before, "Drop console restoration");
    assert_eq!(count, 6, "native focus and mouse record count");
    assert_eq!(
        [records[0].EventType, records[1].EventType],
        [FOCUS_EVENT as u16; 2],
        "native focus record tags"
    );
    // SAFETY: the preceding exact count/tag assertions establish both active
    // union variants before either FocusEvent is read.
    let focus = unsafe {
        [
            records[0].Event.FocusEvent.bSetFocus,
            records[1].Event.FocusEvent.bSetFocus,
        ]
    };
    assert_eq!(focus, [0, 1], "native focus states");
    for (record, expected) in records[2..].iter().zip([
        (9, 3, FROM_LEFT_1ST_BUTTON_PRESSED, 0),
        (9, 3, 0, 0),
        (12, 4, 120 << 16, MOUSE_WHEELED),
        (8, 5, 0xff88_0000, MOUSE_WHEELED),
    ]) {
        assert_eq!(record.EventType, MOUSE_EVENT as u16);
        // SAFETY: the checked tag identifies the active mouse variant.
        let mouse = unsafe { record.Event.MouseEvent };
        let position = mouse.dwMousePosition;
        assert_eq!(
            (
                position.X,
                position.Y,
                mouse.dwButtonState,
                mouse.dwEventFlags
            ),
            expected
        );
        assert_eq!(mouse.dwControlKeyState, 0);
    }
    super::console_input::verify_fixture()
}

/// The isolated test editor must receive interrupts even when the runner
/// that created the pseudoconsole ignores Ctrl+C. Check the mode handed to
/// us by Kuru before changing any process-local signal policy.
#[cfg(feature = "test-support")]
pub fn prepare_test_editor_interrupt() -> io::Result<()> {
    use windows_sys::Win32::System::Console::{ENABLE_PROCESSED_INPUT, SetConsoleCtrlHandler};
    if mode(&stream(StandardStream::Input)?)? & ENABLE_PROCESSED_INPUT == 0 {
        return Err(io::Error::other(
            "editor did not receive processed console input",
        ));
    }
    // SAFETY: a null handler and FALSE restore this disposable child's
    // normal Ctrl+C processing. No callback or externally owned data.
    if unsafe { SetConsoleCtrlHandler(None, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Apply an unusual valid baseline in an isolated console fixture, so tests
/// distinguish exact restoration from crossterm's hard-coded default bits.
#[cfg(feature = "test-support")]
pub fn configure_test_baseline() -> io::Result<ConsoleModes> {
    configure_baseline(
        &stream(StandardStream::Input)?,
        &stream(StandardStream::Output)?,
    )
}

#[cfg(feature = "test-support")]
fn configure_baseline(input: &OwnedHandle, output: &OwnedHandle) -> io::Result<ConsoleModes> {
    use windows_sys::Win32::System::Console::{
        ENABLE_ECHO_INPUT, ENABLE_EXTENDED_FLAGS, ENABLE_INSERT_MODE, ENABLE_LINE_INPUT,
        ENABLE_PROCESSED_INPUT, ENABLE_PROCESSED_OUTPUT, ENABLE_QUICK_EDIT_MODE,
        ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    };
    let input_mode = (mode(input)?
        | ENABLE_EXTENDED_FLAGS
        | ENABLE_LINE_INPUT
        | ENABLE_INSERT_MODE
        | ENABLE_PROCESSED_INPUT)
        & !(ENABLE_ECHO_INPUT | ENABLE_QUICK_EDIT_MODE);
    let output_mode =
        (mode(output)? | ENABLE_PROCESSED_OUTPUT) & !ENABLE_VIRTUAL_TERMINAL_PROCESSING;
    set(input, input_mode)?;
    set(output, output_mode)?;
    Ok(ConsoleModes {
        input: input_mode,
        output: output_mode,
    })
}
