//! Linux launch for the explicit restrictive shell profiles.
//!
//! The process group leader keeps the only notification listener. The
//! restricted child loses the setup channel before executing the shell.
//! No response authorizes a target syscall to continue with mutable input.
//!
//! The image query requires one runnable task per address space. Threads,
//! language runtimes and builds that need them can fail to start. Ordinary
//! fork and blocking vfork remain available. Unrestricted launches do not
//! enter this path.

use nix::{libc, poll::PollFlags};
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
    process::{Child, Command, ExitCode, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

mod buffer;
mod connections;
mod files;
mod kernel;
mod mask;
mod network;
mod rename;
mod request;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const BROKER: &str = "--internal-linux-shell";
const ENTER: &str = "--internal-linux-shell-enter";
const POLICY: &str = "KURU_INTERNAL_SHELL_POLICY";
static REGISTERED: AtomicBool = AtomicBool::new(false);

enum Images {
    System,
    #[cfg(feature = "test-support")]
    SystemAndProcessFixture,
}

/// A library running in an arbitrary host cannot assume that re-executing it
/// would reach this dispatcher. Only hosts which called it may start a broker.
pub fn unavailable() -> Option<&'static str> {
    if !REGISTERED.load(Ordering::Acquire) {
        Some("Linux shell dispatcher unavailable in this host")
    } else if rustix::process::geteuid().is_root() {
        Some("Linux restrictions require an unprivileged user")
    } else {
        None
    }
}

/// Call once in the executable before startup. On a reserved invocation
/// return the code immediately, even if this child cannot install the policy.
pub fn dispatch() -> Option<ExitCode> {
    dispatch_with(Images::System)
}

/// Only the platform process fixture invokes its own thread and socket
/// probes inside the restricted shell. Never infer this from argv or env.
#[cfg(feature = "test-support")]
pub fn dispatch_process_fixture() -> Option<ExitCode> {
    dispatch_with(Images::SystemAndProcessFixture)
}

fn dispatch_with(images: Images) -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    let entry = args.next();
    let broker = match entry.as_deref().and_then(|name| name.to_str()) {
        Some(BROKER) => true,
        Some(ENTER) => false,
        _ => {
            REGISTERED.store(true, Ordering::Release);
            return None;
        }
    };
    let execute = || -> Result<ExitCode> {
        let source = args.next().ok_or("missing command")?;
        let source = source.to_str().ok_or("invalid command")?;
        if args.next().is_some() || rustix::process::geteuid().is_root() {
            return Err("unsupported shell host".into());
        }
        // The reserved entry runs before the host opens files or starts a
        // runtime. Never alter a shared descriptor table.
        let mut tasks = std::fs::read_dir("/proc/self/task")?;
        if tasks.next().transpose()?.is_none() || tasks.next().is_some() {
            return Err("late shell dispatch".into());
        }
        drop(tasks);
        let descriptors = std::fs::read_dir("/proc/self/fd")?
            .map(|entry| entry.map(|item| (item.file_name(), item.path())))
            .collect::<io::Result<Vec<_>>>()?;
        for (name, path) in descriptors {
            let fd = name.to_string_lossy().parse::<i32>()?;
            // The directory iterator itself has closed by now. A launcher
            // may have passed other files through exec without CLOEXEC.
            if fd <= libc::STDERR_FILENO
                || std::fs::symlink_metadata(path)
                    .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                continue;
            }
            if !broker {
                return Err("unexpected inherited descriptor".into());
            }
            // Only the fresh broker discards inherited handles. The child
            // independently requires a clean table before taking the policy.
            nix::unistd::close(fd)?;
        }
        let code = if broker {
            run(source, serde_json::from_str(&std::env::var(POLICY)?)?)?
        } else {
            enter(source, images)?
        };
        Ok(ExitCode::from(u8::try_from(code)?))
    };
    // Only a fully armed child can emit READY. Never print untrusted launch
    // data or caller environment in an error.
    Some(execute().unwrap_or(ExitCode::from(125)))
}

pub(super) fn command(profile: &super::Profile<'_>, source: &str) -> io::Result<Command> {
    if unavailable().is_some() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut command = Command::new(crate::running_executable()?);
    command
        .args([BROKER, source])
        .current_dir(profile.workspace.path())
        .env_clear()
        .env(
            POLICY,
            serde_json::to_string(&files::Policy::try_from(profile)?)?,
        );
    #[cfg(feature = "test-support")]
    if let Some(path) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", path);
    }
    Ok(command)
}

// Trusted, single-threaded group leader. The broker retains the actual
// directory handles through the very last mediated request.
fn run(source: &str, policy: files::Policy) -> Result<i32> {
    let network = policy.network;
    let rules = files::Rules::checked(policy)?;
    // When an intermediate shell exits, keep the group leader above
    // orphaned tasks in the ancestry checked by Yama for procfs reads.
    nix::sys::prctl::set_child_subreaper(true)?;
    let (parent, child) = UnixStream::pair()?;
    let mut command = Command::new(crate::running_executable()?);
    command
        .args([ENTER, source])
        .stdin(Stdio::from(OwnedFd::from(child)))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C");
    if let Some(path) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", path);
    }
    if let Some(path) = rules.scratch() {
        for key in ["TMPDIR", "TMP", "TEMP", "HOME"] {
            command.env(key, path);
        }
    }
    let mut child = {
        let _lock = super::super::spawn_lock();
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
    use rustix::process::{Pid, WaitOptions, waitpid};
    let listener = receive(parent)?;
    if network {
        // The exact, unreaped child is still in trusted setup. Probe the
        // kernel permission needed to connect one of its Internet sockets
        // before serving even the first descriptor request.
        use rustix::process::{PidfdFlags, PidfdGetfdFlags, pidfd_getfd, pidfd_open};
        let task = pidfd_open(Pid::from_child(child), PidfdFlags::empty())?;
        drop(pidfd_getfd(
            task,
            libc::STDIN_FILENO,
            PidfdGetfdFlags::empty(),
        )?);
    }
    let id = listener.as_raw_fd();
    let shell = Pid::from_child(child);
    let mut pending = Vec::new();
    loop {
        // Reap adopted children of this owned group. Only the original
        // shell's exit ends mediation and supplies the command's status.
        while let Some((pid, status)) =
            rustix::io::retry_on_intr(|| waitpid(None, WaitOptions::NOHANG))?
        {
            if pid == shell {
                return Ok(status.exit_status().unwrap_or(125));
            }
        }
        let (signals, ready) = connections::readiness(&listener, &pending)?;
        for index in (0..pending.len()).rev() {
            if !seccompy::check_validity(id, &pending[index].1)? {
                pending.swap_remove(index);
            } else if ready[index] {
                let (socket, event) = pending.swap_remove(index);
                request::answer(id, event, 0, connections::complete(&socket).map(|()| None))?;
            }
        }
        if signals.is_empty() {
            continue;
        }
        if !signals.contains(PollFlags::POLLIN) {
            // No task retains the filter once the listener reports hangup.
            return Ok(child.wait()?.code().unwrap_or(125));
        }
        let notification = match seccompy::receive_notification(id) {
            Ok(notification) => notification,
            Err(seccompy::ReceiveNotificationError::Interrupted) => continue,
            Err(error) => return Err(error.into()),
        };
        request::serve(id, notification, &rules, network, &mut pending)?;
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
fn enter(source: &str, images: Images) -> Result<i32> {
    use std::os::unix::fs::MetadataExt;
    // The setup channel only carries a listener to the waiting broker.
    // Refuse a direct invocation with a substituted input socket.
    let peer = rustix::net::sockopt::socket_peercred(io::stdin())?;
    if Some(peer.pid) != rustix::process::getppid() || peer.uid != rustix::process::geteuid() {
        return Err("unexpected setup peer".into());
    }
    let broker = std::fs::metadata(format!("/proc/{}/exe", peer.pid.as_raw_nonzero()))?;
    let image = std::fs::metadata("/proc/self/exe")?;
    if (broker.dev(), broker.ino()) != (image.dev(), image.ino()) {
        return Err("unexpected setup image".into());
    }
    let null = File::open("/dev/null")?;
    let listener = kernel::install(images)?;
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
