#![cfg(all(unix, feature = "test-support"))]

// Keep the PTY spawn in a dedicated test executable, separate from the
// concurrent descriptor inheritance tests.
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::{
    io::Read,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[test]
fn attached_children_return_foreground_and_terminal_modes_even_after_suspension() {
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let _writer = pair.master.take_writer().unwrap();
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_kuru-platform-process-fixture"));
    command.arg("attached-owner");
    command.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = pair.slave.spawn_command(command).unwrap();
    drop(pair.slave);
    let (send, output) = mpsc::channel();
    let drain = thread::spawn(move || {
        let mut text = String::new();
        // Unix PTYs can return EIO at EOF.
        let _ = reader.read_to_string(&mut text);
        let _ = send.send(text);
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if start.elapsed() > Duration::from_secs(45) {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        thread::sleep(Duration::from_millis(10));
    };
    let text = output
        .recv_timeout(Duration::from_secs(10))
        .expect("terminal remained open");
    drain.join().unwrap();
    assert!(
        status.as_ref().is_some_and(|s| s.success()),
        "fixture status {status:?} (None means timeout)\n{text}"
    );
    for mode in ["resume", "stop", "exit"] {
        assert!(text.contains(&format!("reclaimed after {mode}")), "{text}");
    }
}
