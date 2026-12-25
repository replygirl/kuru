//! One lock around this user's Credential Manager calls.
//!
//! Credential Manager loses updates when calls for different credentials
//! overlap, even from separate processes. A read can miss a completed write,
//! and a deleted credential can return. Holding one named mutex around each
//! call prevents both.
//!
//! Remove this module once Kuru pins a `windows-native-keyring-store` release
//! that contains its pull request 21, which fixes issue 20 the same way.
//! Version 1.1.0 does not contain it.

use super::security::{PrivateSecurity, user_sid_bytes};
use std::{
    io,
    marker::PhantomData,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use windows_sys::Win32::{
    Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0},
    System::Threading::{
        CreateMutexW, INFINITE, MUTEX_ALL_ACCESS, ReleaseMutex, WaitForSingleObject,
    },
};

/// The fixed crate's own name, so that its users and Kuru exclude each other.
/// A thread may own a mutex repeatedly, so Kuru can later hold both.
const NAME_PREFIX: &str = r"Global\windows-native-keyring-store-";

/// Held from acquisition until drop, by the acquiring thread only.
pub(crate) struct CredentialLock {
    mutex: OwnedHandle,
    // Windows accepts a release only from the owning thread.
    _owning_thread: PhantomData<*const ()>,
}

impl CredentialLock {
    /// Block until the current holder releases the lock or exits. Callers
    /// already make native credential calls on a blocking thread.
    pub(crate) fn acquire() -> io::Result<Self> {
        Self::wait(open(&user_name()?)?, INFINITE)
    }

    /// Fails at once if another thread or process holds the lock.
    #[cfg(test)]
    pub(crate) fn try_acquire() -> io::Result<Self> {
        Self::wait(open(&user_name()?)?, 0)
    }

    fn wait(mutex: OwnedHandle, milliseconds: u32) -> io::Result<Self> {
        // SAFETY: the owned mutex handle stays live throughout the wait.
        let status = unsafe { WaitForSingleObject(mutex.as_raw_handle(), milliseconds) };
        let error = io::Error::last_os_error();
        match status {
            WAIT_OBJECT_0 => {}
            // The last holder exited during a call and this thread now owns
            // the lock. The lock itself guards no state to repair. The next
            // reader's manifest recovery settles that holder's publication.
            WAIT_ABANDONED => {}
            _ => return Err(error),
        }
        Ok(Self {
            mutex,
            _owning_thread: PhantomData,
        })
    }
}

impl Drop for CredentialLock {
    fn drop(&mut self) {
        // SAFETY: this thread owns the live mutex; the guard cannot move.
        unsafe { ReleaseMutex(self.mutex.as_raw_handle()) };
    }
}

/// The credential set belongs to the Windows user, across sign-in sessions.
fn user_name() -> io::Result<Vec<u16>> {
    let mut name = NAME_PREFIX.to_owned();
    for byte in user_sid_bytes()? {
        name.push_str(&format!("{byte:02x}"));
    }
    Ok(wide(&name))
}

fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain(Some(0)).collect()
}

fn open(name: &[u16]) -> io::Result<OwnedHandle> {
    // An elevated process would otherwise create a mutex that the same user's
    // ordinary processes cannot open.
    let security = PrivateSecurity::new(MUTEX_ALL_ACCESS, false)?;
    let attributes = security.attributes();
    // SAFETY: the name is NUL-terminated, and the descriptor outlives the call.
    let mutex = unsafe { CreateMutexW(&attributes, 0, name.as_ptr()) };
    if mutex.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful creation or opening transfers one owned handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(mutex) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::process::{NativeSpawnSpec, Stdio};
    use std::time::Duration;
    use tokio::io::AsyncReadExt;

    const NAME: &str = "KURU_CREDENTIAL_LOCK_NAME";
    const ROLE: &str = "KURU_CREDENTIAL_LOCK_ROLE";

    fn unique_name() -> String {
        format!(r"Local\kuru-test-{}", uuid::Uuid::new_v4())
    }

    /// Run this binary's child role against `name` and wait for its exit.
    async fn child(role: &str, name: &str) {
        let mut spec = NativeSpawnSpec::new(
            std::env::current_exe().unwrap(),
            std::env::current_dir().unwrap(),
        );
        spec.args = [
            "--exact",
            "windows::credential_lock::tests::lock_excludes_other_processes_and_outlives_one_that_exits_holding_it",
        ]
        .map(Into::into)
        .into();
        spec.environment = vec![(ROLE.into(), role.into()), (NAME.into(), name.into())];
        for key in ["SystemRoot", "LLVM_PROFILE_FILE"] {
            spec.environment
                .extend(std::env::var_os(key).map(|value| (key.into(), value)));
        }
        spec.stdout = Stdio::Pipe;
        let mut child = spec.spawn().await.unwrap();
        let mut report = String::new();
        let mut stdout = child.take_stdout().unwrap();
        stdout.read_to_string(&mut report).await.unwrap();
        let status = child.wait(Duration::from_secs(30)).await.unwrap();
        // A renamed test would match nothing and still exit successfully.
        assert!(
            status.success() && report.contains("1 passed"),
            "child role {role} failed: {report}"
        );
    }

    #[tokio::test]
    async fn lock_excludes_other_processes_and_outlives_one_that_exits_holding_it() {
        if let (Ok(role), Ok(name)) = (std::env::var(ROLE), std::env::var(NAME)) {
            let lock = CredentialLock::wait(open(&wide(&name)).unwrap(), 0);
            assert_eq!(lock.is_err(), role == "find it held");
            // Exit without releasing a lock that this role acquired.
            std::mem::forget(lock);
            return;
        }

        let name = unique_name();
        let held = CredentialLock::wait(open(&wide(&name)).unwrap(), INFINITE).unwrap();
        child("find it held", &name).await;
        drop(held);

        // This handle keeps the mutex alive, so that each exit abandons it.
        let mutex = open(&wide(&name)).unwrap();
        child("exit holding it", &name).await;
        // SAFETY: the owned mutex handle stays live; a zero wait never blocks.
        let status = unsafe { WaitForSingleObject(mutex.as_raw_handle(), 0) };
        assert_eq!(status, WAIT_ABANDONED);
        // SAFETY: the abandoned wait gave this thread the live mutex.
        assert_ne!(unsafe { ReleaseMutex(mutex.as_raw_handle()) }, 0);
        child("exit holding it", &name).await;
        drop(CredentialLock::wait(mutex, INFINITE).unwrap());
    }

    #[test]
    fn an_unusable_lock_name_is_an_error() {
        let name = wide(&unique_name());
        // SAFETY: the name is NUL-terminated; defaults apply to the rest.
        let event = unsafe {
            windows_sys::Win32::System::Threading::CreateEventW(
                std::ptr::null(),
                1,
                0,
                name.as_ptr(),
            )
        };
        assert!(!event.is_null());
        // SAFETY: successful creation transfers one owned handle.
        let _event = unsafe { OwnedHandle::from_raw_handle(event) };
        assert!(open(&name).is_err(), "an event was opened as a mutex");
    }
}
