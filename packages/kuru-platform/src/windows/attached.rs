//! Argument splitting and native console handoff for interactive commands.

use super::{
    console::ConsoleModeGuard,
    process::{Console, Lifetime, NativeSpawnSpec, StandardStream, inherited_stdio},
};
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    process::ExitStatus,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler},
    UI::Shell::CommandLineToArgvW,
};

/// Parse a nonempty Windows command as argv without interpreting shell text.
pub fn split_command(command: &OsStr) -> io::Result<Vec<OsString>> {
    let mut wide: Vec<_> = command.encode_wide().collect();
    if wide.is_empty() || wide.contains(&0) {
        return Err(io::Error::other("invalid Windows program"));
    }
    wide.push(0);
    let mut count = 0;
    // SAFETY: terminated input and valid writable count. The single returned
    // allocation owns count pointers and their terminated UTF-16 strings.
    let argv = unsafe { CommandLineToArgvW(wide.as_ptr(), &mut count) };
    if argv.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: every element is copied before the allocation is released.
    let result = unsafe {
        std::slice::from_raw_parts(argv, count as usize)
            .iter()
            .map(|&arg| {
                let mut len = 0;
                while *arg.add(len) != 0 {
                    len += 1;
                }
                OsString::from_wide(std::slice::from_raw_parts(arg, len))
            })
            .collect()
    };
    // SAFETY: CommandLineToArgvW's allocation is uniquely owned here.
    unsafe { LocalFree(argv.cast()) };
    Ok(result)
}

// A handler belongs to this process alone. The inheritable ignore flag
// (passing NULL) would also suppress the attached program's interrupts.
unsafe extern "system" fn handle_interrupt(event: u32) -> i32 {
    i32::from(matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT))
}

struct InterruptGuard;

impl Drop for InterruptGuard {
    fn drop(&mut self) {
        // SAFETY: remove only our static handler after its installation.
        unsafe { SetConsoleCtrlHandler(Some(handle_interrupt), 0) };
    }
}

/// Run an owned foreground program on the caller's console and wait for
/// its Job, allowing interactive work of arbitrary duration.
pub async fn run_attached(mut spec: NativeSpawnSpec) -> io::Result<ExitStatus> {
    let mut console = ConsoleModeGuard::capture()?;
    // SAFETY: the static callback has no captured state or pointer arguments.
    if unsafe { SetConsoleCtrlHandler(Some(handle_interrupt), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let _interrupt = InterruptGuard;
    spec.lifetime = Lifetime::OwnedJob;
    spec.console = Console::Inherit;
    spec.stdin = inherited_stdio(StandardStream::Input)?;
    spec.stdout = inherited_stdio(StandardStream::Output)?;
    spec.stderr = inherited_stdio(StandardStream::Error)?;
    let outcome = async {
        let mut child = spec.spawn().await?;
        loop {
            if let Some(status) = child.try_wait()? {
                break Ok(status);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
    .await;
    console.restore()?;
    console.discard_input()?;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_program_keeps_quoted_arguments_and_metacharacters_literal() {
        let command = r#""C:\My Writer\edit.exe" --wait "a b" "猫 & %PATH%" """#;
        assert_eq!(
            split_command(command.as_ref()).unwrap(),
            [r"C:\My Writer\edit.exe", "--wait", "a b", "猫 & %PATH%", ""]
        );
        assert!(split_command(OsStr::new("")).is_err());
        assert!(split_command(OsStr::new("a\0b")).is_err());
        // SAFETY: only integer event codes are passed to the stateless callback.
        unsafe {
            assert_eq!(handle_interrupt(CTRL_C_EVENT), 1);
            assert_eq!(handle_interrupt(CTRL_BREAK_EVENT), 1);
            assert_eq!(handle_interrupt(2), 0);
        }
    }
}
