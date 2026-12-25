//! Native launch proof for the package fixture. No product entrypoint.
//!
//! The process group leader keeps the only notification listener. The
//! restricted child loses the setup channel before executing the shell.
//! No response authorizes a target syscall to continue with mutable input.
//!
//! This proof requires one runnable task per address space. Threads,
//! language runtimes and builds that need them can fail to start. Ordinary
//! fork and blocking vfork remain available. The proof enables no application
//! profile and does not affect unrestricted launches.

use nix::{
    libc,
    poll::{PollFd, PollFlags, poll},
};
use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};
use std::{
    error::Error,
    fs::File,
    io::{self, IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, AsRawFd, OwnedFd},
        unix::{net::UnixStream, process::CommandExt},
    },
    process::{Child, Command, Stdio},
};

mod buffer;
mod files;
mod kernel;
mod network;
mod request;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Trusted, single-threaded group leader. Tests run in a temporary workspace.
pub fn run(source: &str, writes: bool, network: bool) -> Result<i32> {
    let rules = files::Rules::fixture(writes)?;
    let (parent, child) = UnixStream::pair()?;
    let mut command = Command::new(crate::running_executable()?);
    command
        .args(["enter", source])
        .stdin(Stdio::from(OwnedFd::from(child)))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C");
    if let Some(path) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", path);
    }
    if writes {
        command.env("TMPDIR", rules.scratch());
    }
    let mut child = {
        let _lock = super::spawn_lock();
        let child = command.spawn()?;
        drop(command);
        child
    };
    let result = serve(&parent, &mut child, rules, network);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn serve(
    parent: &UnixStream,
    child: &mut Child,
    rules: files::Rules,
    network: bool,
) -> Result<i32> {
    let listener = receive(parent)?;
    if network {
        // The exact, unreaped child is still in trusted setup. Probe the
        // kernel permission needed to connect one of its Internet sockets
        // before serving even the first descriptor request.
        use rustix::process::{Pid, PidfdFlags, PidfdGetfdFlags, pidfd_getfd, pidfd_open};
        let task = pidfd_open(Pid::from_child(child), PidfdFlags::empty())?;
        drop(pidfd_getfd(
            task,
            libc::STDIN_FILENO,
            PidfdGetfdFlags::empty(),
        )?);
    }
    let id = listener.as_raw_fd();
    let mut fds = [PollFd::new(listener.as_fd(), PollFlags::POLLIN)];
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code().unwrap_or(125));
        }
        match poll(&mut fds, 50_u16) {
            Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
        if !fds[0]
            .revents()
            .is_some_and(|f| f.contains(PollFlags::POLLIN))
        {
            // No task retains the filter once the listener reports hangup.
            return Ok(child.wait()?.code().unwrap_or(125));
        }
        let notification = match seccompy::receive_notification(id) {
            Ok(notification) => notification,
            Err(seccompy::ReceiveNotificationError::Interrupted) => continue,
            Err(error) => return Err(error.into()),
        };
        request::serve(id, notification, &rules, network)?;
    }
}

fn receive(parent: &UnixStream) -> Result<OwnedFd> {
    let mut buffer = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = RecvAncillaryBuffer::new(&mut buffer);
    let mut tag = [0];
    let message = recvmsg(
        parent,
        &mut [IoSliceMut::new(&mut tag)],
        &mut control,
        RecvFlags::CMSG_CLOEXEC,
    )?;
    if message.bytes == 1
        && tag == [1]
        && let Some(RecvAncillaryMessage::ScmRights(mut rights)) = control.drain().next()
        && let Some(listener) = rights.next()
    {
        return Ok(listener);
    }
    Err("enforcement unavailable before launch".into())
}

/// Child setup. The last filter denies sendmsg and policy changes before exec.
/// Readiness also exercises dynamic loading through the descriptor channel.
pub fn enter(source: &str) -> Result<i32> {
    let null = File::open("/dev/null")?;
    let listener = kernel::install()?;
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    let rights = [listener.as_fd()];
    if !control.push(SendAncillaryMessage::ScmRights(&rights))
        || sendmsg(
            io::stdin(),
            &[IoSlice::new(&[1])],
            &mut control,
            SendFlags::NOSIGNAL,
        )? != 1
    {
        return Err("cannot transfer listener".into());
    }
    drop(listener);
    nix::unistd::dup2_stdin(null)?;
    kernel::finish()?;
    // Readiness requires the kernel to deliver at least one descriptor
    // from our parent, even if /bin/sh happens to be statically linked.
    drop(File::open("/dev/null")?);
    let err = Command::new("/bin/sh")
        .args([
            "-c",
            "printf R || exit 125; exec /bin/sh -c \"$1\"",
            "sh",
            source,
        ])
        .exec();
    Err(err.into())
}
