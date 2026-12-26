//! Driven only by the platform test on an isolated controlling terminal.
use kuru_platform::unix::run_attached;
use nix::{
    sys::{
        signal::{SigSet, Signal, raise},
        termios::{LocalFlags, SetArg, tcgetattr, tcsetattr},
    },
    unistd::{getpgrp, getpid, tcgetpgrp},
};
use std::{
    env, io,
    process::{Command, ExitCode},
    thread,
    time::{Duration, Instant},
};

pub(super) fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let input = io::stdin();
    let mode = env::args()
        .nth(1)
        .ok_or("expected an attached fixture mode")?;
    if mode != "attached-owner" {
        assert_eq!(getpgrp(), getpid());
        // Wait for the owner to hand off before generating a deliberate
        // stop. Terminal I/O during spawn can itself stop a background child.
        let start = Instant::now();
        while tcgetpgrp(&input)? != getpgrp() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "missing foreground handoff"
            );
            thread::sleep(Duration::from_millis(5));
        }
        let mut changed = tcgetattr(&input)?;
        changed.local_flags.toggle(LocalFlags::ECHO);
        tcsetattr(&input, SetArg::TCSANOW, &changed)?;
        match mode.as_str() {
            "stop" => {
                raise(Signal::SIGSTOP)?;
                return Err("user suspension was resumed".into());
            }
            "resume" => raise(Signal::SIGTTIN)?,
            "exit" => {}
            _ => return Err("unexpected child mode".into()),
        }
        assert_eq!(tcgetpgrp(&input)?, getpgrp());
        return Ok(ExitCode::from(17));
    }

    let modes = tcgetattr(&input)?;
    let blocked = SigSet::thread_get_mask()?.contains(Signal::SIGTTOU);
    for mode in ["resume", "stop", "exit"] {
        let mut child = Command::new(env::current_exe()?);
        child.arg(mode);
        let result = run_attached(child);
        assert_eq!(tcgetpgrp(&input)?, getpgrp());
        assert_eq!(tcgetattr(&input)?, modes);
        assert_eq!(
            SigSet::thread_get_mask()?.contains(Signal::SIGTTOU),
            blocked
        );
        if mode == "stop" {
            assert_eq!(
                result
                    .err()
                    .ok_or("suspended program succeeded")?
                    .to_string(),
                "foreground program suspended"
            );
        } else {
            assert_eq!(result?.code(), Some(17));
        }
        println!("reclaimed after {mode}");
    }
    Ok(ExitCode::SUCCESS)
}
