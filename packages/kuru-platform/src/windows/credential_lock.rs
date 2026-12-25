//! One lock around this user's Credential Manager calls.
//!
//! Credential Manager loses updates when calls for different credentials
//! overlap, even from separate processes. A read can miss a completed write,
//! and a deleted credential can return. Holding one named mutex around each
//! call prevents both. `windows-native-keyring-store` measured this in its
//! issue 20 and fixed it the same way in pull request 21, after 1.1.0.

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
    /// Wait until the current holder releases the lock or exits.
    pub(crate) fn acquire() -> io::Result<Self> {
        let mutex = open(&user_name()?)?;
        // SAFETY: the owned mutex handle stays live throughout the wait.
        match unsafe { WaitForSingleObject(mutex.as_raw_handle(), INFINITE) } {
            // The lock guards single calls, so a holder that exited leaves
            // no shared state here to repair.
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self {
                mutex,
                _owning_thread: PhantomData,
            }),
            _ => Err(io::Error::last_os_error()),
        }
    }

    /// Whether another thread or process holds the lock right now.
    #[cfg(test)]
    pub(crate) fn held_elsewhere() -> bool {
        let mutex = open(&user_name().unwrap()).unwrap();
        // SAFETY: the owned mutex handle stays live; a zero wait never blocks.
        match unsafe { WaitForSingleObject(mutex.as_raw_handle(), 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => {
                drop(Self {
                    mutex,
                    _owning_thread: PhantomData,
                });
                false
            }
            windows_sys::Win32::Foundation::WAIT_TIMEOUT => true,
            _ => panic!("probe credential lock: {}", io::Error::last_os_error()),
        }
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
    Ok(name.encode_utf16().chain(Some(0)).collect())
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

    const ROLE: &str = "KURU_CREDENTIAL_LOCK_ROLE";

    /// Run this binary's child role to its end and return its test report.
    async fn child(role: &str) -> String {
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
        spec.environment.push((ROLE.into(), role.into()));
        for key in ["SystemRoot", "LLVM_PROFILE_FILE"] {
            if let Some(value) = std::env::var_os(key) {
                spec.environment.push((key.into(), value));
            }
        }
        spec.stdout = Stdio::Pipe;
        let mut child = spec.spawn().await.unwrap();
        let mut report = String::new();
        let mut stdout = child.take_stdout().unwrap();
        stdout.read_to_string(&mut report).await.unwrap();
        let status = child.wait(Duration::from_secs(30)).await.unwrap();
        assert!(status.success(), "child role {role} failed: {report}");
        report
    }

    #[tokio::test]
    async fn lock_excludes_other_processes_and_outlives_one_that_exits_holding_it() {
        match std::env::var(ROLE).as_deref() {
            Ok("probe") => {
                assert!(CredentialLock::held_elsewhere(), "the lock was free");
                return;
            }
            Ok(_) => {
                std::mem::forget(CredentialLock::acquire().unwrap());
                return;
            }
            Err(_) => {}
        }

        // Keep the kernel object alive so that the exit abandons it.
        let _retained = open(&user_name().unwrap()).unwrap();
        let held = CredentialLock::acquire().unwrap();
        // A renamed test would match nothing and still exit successfully.
        assert!(child("probe").await.contains("1 passed"));
        drop(held);
        assert!(child("exit holding").await.contains("1 passed"));
        drop(CredentialLock::acquire().unwrap());
    }

    #[test]
    fn an_unusable_lock_name_is_an_error() {
        let name: Vec<_> = format!(r"Local\kuru-test-{}", uuid::Uuid::new_v4())
            .encode_utf16()
            .chain(Some(0))
            .collect();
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
