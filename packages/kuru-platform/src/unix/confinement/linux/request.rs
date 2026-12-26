use super::{files::Rules, io, libc, network};
use rustix::fs::{Mode, OFlags, openat, readlinkat};
use rustix::process::{Pid, PidfdFlags, PidfdGetfdFlags, pidfd_getfd, pidfd_open};
use seccompy::{AddDescriptorOptions, SeccompNotif, SendResponseError};
use std::{
    ffi::OsStr,
    fs::File,
    io::Read,
    os::{
        fd::{AsRawFd, OwnedFd, RawFd},
        unix::{ffi::OsStrExt, fs::FileExt},
    },
    path::{Path, PathBuf},
};

pub(super) struct Request<'a> {
    listener: RawFd,
    event: &'a SeccompNotif,
    task: File,
}

pub(super) type Reply = io::Result<Option<(OwnedFd, bool)>>;

pub(super) fn denied() -> io::Error {
    io::Error::from_raw_os_error(libc::EPERM)
}

impl Request<'_> {
    pub fn check(&self) -> io::Result<()> {
        if seccompy::check_validity(self.listener, self.event).map_err(io::Error::other)? {
            Ok(())
        } else {
            Err(denied())
        }
    }

    // The listener is private to this process group. Open the kernel's
    // handle for the requesting thread, revalidate the pending identity
    // before reading, then operate only on our own bounded copy.
    pub fn copy(&self, address: u64, bytes: &mut [u8]) -> io::Result<usize> {
        let memory = File::from(openat(
            &self.task,
            "mem",
            OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        self.check()?;
        let read = memory.read_at(bytes, address)?;
        self.check()?;
        Ok(read)
    }

    pub fn path(&self, fd: i32, address: u64) -> io::Result<PathBuf> {
        let mut bytes = [0; libc::PATH_MAX as usize];
        let count = self.copy(address, &mut bytes)?;
        let end = bytes[..count]
            .iter()
            .position(|n| *n == 0)
            .ok_or_else(denied)?;
        let name = Path::new(OsStr::from_bytes(&bytes[..end]));
        if name.as_os_str().is_empty() {
            return Err(denied());
        }
        if name.is_absolute() {
            return Ok(name.to_owned());
        }
        let relative = if fd == libc::AT_FDCWD {
            "cwd".to_owned()
        } else {
            format!("fd/{fd}")
        };
        let base = readlinkat(&self.task, relative, Vec::new())?;
        let directory = Path::new(OsStr::from_bytes(base.as_bytes()));
        if !directory.is_absolute() {
            return Err(denied());
        }
        self.check()?;
        Ok(directory.join(name))
    }

    // Multicall utilities ask for their own image at startup. Never resume
    // readlink with a path another task could change, or resolve other links.
    fn image(&self, path: u64, output: u64, capacity: u64) -> io::Result<i64> {
        const SELF: &[u8] = b"/proc/self/exe\0";
        let mut name = [0; SELF.len()];
        if self.copy(path, &mut name)? != name.len() || name != SELF {
            return Err(denied());
        }
        let image = readlinkat(&self.task, "exe", Vec::new())?;
        self.check()?;
        let bytes = image.as_bytes();
        if !bytes.starts_with(b"/usr/") || bytes.len() >= libc::PATH_MAX as usize {
            return Err(denied());
        }
        // Linux takes a signed int and returns at most that many bytes,
        // excluding the terminator. A zero-length request is invalid.
        let size = usize::try_from(capacity as i32)
            .map_err(|_| denied())?
            .min(bytes.len());

        // Pin the task and address space before validating the notification.
        // The filter excludes threads and concurrent VM sharing. Nonfatal
        // signals stay deferred while serving this request. No numeric PID
        // lookup or untrusted source bytes enter the actual copy.
        let maps = File::from(openat(
            &self.task,
            "maps",
            OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        self.check()?;
        const LIMIT: usize = 256 * 1024;
        let mut regions = String::new();
        maps.take((LIMIT + 1) as u64).read_to_string(&mut regions)?;
        if regions.len() > LIMIT || !super::buffer::output(&regions, output, size) {
            return Err(denied());
        }
        let memory = File::from(openat(
            &self.task,
            "mem",
            OFlags::WRONLY | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        self.check()?;
        if memory.write_at(&bytes[..size], output)? != size {
            return Err(denied());
        }
        self.check()?;
        Ok(size as i64)
    }

    pub fn socket(&self, fd: i32) -> io::Result<OwnedFd> {
        let pid = Pid::from_raw(self.event.pid as i32).ok_or_else(denied)?;
        let process = pidfd_open(pid, PidfdFlags::empty())?;
        self.check()?;
        let socket = pidfd_getfd(process, fd, PidfdGetfdFlags::empty())?;
        self.check()?;
        Ok(socket)
    }

    // Only the isolated, single-threaded broker calls this. Let the kernel
    // apply the task's mask and any directory default ACL on the actual create.
    pub fn create<T>(&self, operation: impl FnOnce() -> rustix::io::Result<T>) -> io::Result<T> {
        let status = File::from(openat(
            &self.task,
            "status",
            OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        self.check()?;
        let mut prefix = Vec::new();
        status.take(512).read_to_end(&mut prefix)?;
        let mask = super::mask::parse(&prefix).ok_or_else(denied)?;
        self.check()?;
        let previous = rustix::process::umask(Mode::from_bits_truncate(mask));
        let result = operation();
        rustix::process::umask(previous);
        Ok(result?)
    }
}

pub(super) fn serve(
    listener: RawFd,
    event: SeccompNotif,
    rules: &Rules,
    network: bool,
    pending: &mut Vec<(OwnedFd, SeccompNotif)>,
) -> super::Result<()> {
    let req = Request {
        listener,
        event: &event,
        // A recycled numeric PID cannot retarget this request's copied
        // path arguments or directory lookups to a different task.
        task: match File::open(format!("/proc/{}", event.pid)) {
            Ok(task) => task,
            Err(_) if !seccompy::check_validity(listener, &event)? => return Ok(()),
            Err(error) => return Err(error.into()),
        },
    };
    if !seccompy::check_validity(listener, &event)? {
        return Ok(());
    }
    let op = event.data.nr as libc::c_long;
    let args = event.data.args;
    let mut returned = 0;
    let mut image = |index: usize| {
        req.image(args[index], args[index + 1], args[index + 2])
            .map(|count| {
                returned = count;
                None
            })
    };
    let result = match op {
        #[cfg(target_arch = "x86_64")]
        libc::SYS_readlink => image(0),
        libc::SYS_readlinkat => image(1),
        libc::SYS_socket if network => network::socket(args),
        libc::SYS_connect if network => match network::connect(&req, args, pending.len()) {
            Ok(Some(socket)) => {
                pending.push((socket, event));
                return Ok(());
            }
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        },
        libc::SYS_socket | libc::SYS_connect => Err(denied()),
        _ => rules.handle(&req, op, args),
    };
    answer(listener, event, returned, result)
}

pub(super) fn answer(
    listener: RawFd,
    event: SeccompNotif,
    returned: i64,
    result: Reply,
) -> super::Result<()> {
    let response = match result {
        Ok(Some((file, close))) => {
            let options = AddDescriptorOptions {
                add_and_respond: true,
                target_descriptor_number: None,
                set_descriptor_close_on_exec: close,
            };
            // Atomic SEND avoids publishing a descriptor to a cancelled request.
            if seccompy::add_descriptor_to_target(listener, &event, file.as_raw_fd(), options)
                .is_ok()
            {
                return Ok(());
            }
            seccompy::fail_syscall(event, libc::EPERM as u16)
        }
        Ok(None) => seccompy::return_syscall(event, returned),
        Err(error) => {
            seccompy::fail_syscall(event, error.raw_os_error().unwrap_or(libc::EPERM) as u16)
        }
    };
    match seccompy::send_response(listener, response) {
        Ok(()) | Err(SendResponseError::Interrupted) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
