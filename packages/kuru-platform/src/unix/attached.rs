//! Foreground handoff to one attached child. Call on a blocking thread.

use super::{GroupPresence, OwnedProcessGroup, Reap, StdioPlan, StdioSlot, Termination};
use nix::{
    sys::{
        signal::{SigSet, SigmaskHow, Signal},
        termios::{SetArg, tcgetattr, tcsetattr},
    },
    unistd::{Pid, getpgrp, tcgetpgrp, tcsetpgrp},
};
use rustix::process::{WaitId, WaitIdOptions, kill_process_group, waitid};
use std::{
    io,
    process::{Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

/// Run a foreground program with inherited terminal input and output. An
/// interrupt goes to the child group. Only the retained owner can signal it.
pub fn run_attached(command: Command) -> io::Result<ExitStatus> {
    let input = io::stdin();
    let original = tcgetattr(&input)?;
    let foreground = tcgetpgrp(&input)?;
    if foreground != getpgrp() {
        return Err(io::Error::other("caller does not own foreground input"));
    }
    let inherit = StdioSlot::Inherit;
    let mut owner = OwnedProcessGroup::spawn(command, StdioPlan::new(inherit, inherit, inherit))?;
    // Block only on this thread, after spawning. A background tcsetpgrp
    // otherwise stops the caller when it tries to reclaim its own terminal.
    let mut block = SigSet::empty();
    block.add(Signal::SIGTTOU);
    let handoff = block.thread_swap_mask(SigmaskHow::SIG_BLOCK).map(|mask| {
        let child = Pid::from_raw(owner.group.as_raw_pid());
        let result = tcsetpgrp(&input, child)
            .map_err(io::Error::from)
            .and_then(|()| wait_foreground(&owner));
        let reclaim = tcsetpgrp(&input, foreground);
        let modes = tcsetattr(&input, SetArg::TCSAFLUSH, &original);
        let restore = mask.thread_set_mask();
        reclaim
            .and(modes)
            .and(restore)
            .map_err(io::Error::from)
            .and(result)
    });
    let status = settle(&mut owner);
    handoff??;
    status
}

fn wait_foreground(owner: &OwnedProcessGroup) -> io::Result<()> {
    let mut resumed = false;
    let flags = WaitIdOptions::EXITED | WaitIdOptions::STOPPED | WaitIdOptions::NOWAIT;
    loop {
        let event = match waitid(WaitId::Pid(owner.group), flags) {
            Ok(Some(event)) => event,
            Ok(None) | Err(rustix::io::Errno::INTR) => continue,
            Err(error) => return Err(error.into()),
        };
        if !event.stopped() {
            return Ok(());
        }
        // The child may have attempted terminal I/O between spawn and the
        // foreground transfer. Resume only that race, never a user suspension.
        let signal = event.stopping_signal();
        if resumed
            || (signal != Some(Signal::SIGTTIN as i32) && signal != Some(Signal::SIGTTOU as i32))
        {
            return Err(io::Error::other("foreground program suspended"));
        }
        resumed = true;
        kill_process_group(owner.group, rustix::process::Signal::CONT)?;
    }
}

fn settle(owner: &mut OwnedProcessGroup) -> io::Result<ExitStatus> {
    // No time limit on editing. Once the program has returned or failed,
    // observe signal, exit, exact reap and group absence in that order.
    let mut progress = owner.cleanup_progress();
    let mut since = Instant::now();
    let mut signalled = false;
    loop {
        if !signalled {
            signalled = match owner.terminate_before_reap() {
                Termination::Signalled(_) => true,
                Termination::Interrupted => false,
                _ => return Err(io::Error::other("foreground process ownership lost")),
            };
        }
        if signalled {
            match owner.reap_if_exited() {
                Reap::Reaped(status) if owner.presence_after_reap() == GroupPresence::Absent => {
                    return Ok(status);
                }
                Reap::Reaped(_) | Reap::NotExited | Reap::Interrupted => {}
                _ => return Err(io::Error::other("foreground process reap failed")),
            }
        }
        if owner.cleanup_progress() != progress {
            progress = owner.cleanup_progress();
            since = Instant::now();
        } else if since.elapsed() >= Duration::from_secs(5) {
            return Err(io::Error::other("foreground cleanup unconfirmed"));
        }
        thread::sleep(Duration::from_millis(10));
    }
}
