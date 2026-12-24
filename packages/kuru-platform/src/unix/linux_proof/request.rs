use super::{files::Rules, io, libc, network};
use rustix::fs::{Mode, OFlags, openat, readlinkat};
use rustix::process::{Pid, PidfdFlags, PidfdGetfdFlags, pidfd_getfd, pidfd_open};
use seccompy::{AddDescriptorOptions, SeccompNotif, SendResponseError};
use std::{
    ffi::OsStr,
    fs::File,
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

    pub fn socket(&self, fd: i32) -> io::Result<OwnedFd> {
        let pid = Pid::from_raw(self.event.pid as i32).ok_or_else(denied)?;
        let process = pidfd_open(pid, PidfdFlags::empty())?;
        self.check()?;
        let socket = pidfd_getfd(process, fd, PidfdGetfdFlags::empty())?;
        self.check()?;
        Ok(socket)
    }
}

pub(super) fn serve(
    listener: RawFd,
    event: SeccompNotif,
    rules: &Rules,
    network: bool,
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
    let result = match op {
        libc::SYS_socket | libc::SYS_connect if network => network::handle(&req, op, args),
        libc::SYS_socket | libc::SYS_connect => Err(denied()),
        _ => rules.handle(&req, op, args),
    };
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
        Ok(None) => seccompy::return_syscall(event, 0),
        Err(error) => {
            seccompy::fail_syscall(event, error.raw_os_error().unwrap_or(libc::EPERM) as u16)
        }
    };
    match seccompy::send_response(listener, response) {
        Ok(()) | Err(SendResponseError::Interrupted) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
