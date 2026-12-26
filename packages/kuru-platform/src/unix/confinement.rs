//! Native restrictions for an owner-managed command. The domain supplies
//! retained paths and protected components. The process group still owns
//! the pipes, launch, cancellation and eventual reap.

use std::{io, process::Command};

#[cfg(any(
    all(test, target_os = "macos"),
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
mod handoff;

#[cfg(all(test, feature = "linux-shell", target_os = "macos"))]
#[path = "confinement/linux/connections.rs"]
mod connections;
#[cfg(all(test, target_os = "macos"))]
#[path = "confinement/linux/mask.rs"]
mod mask;
#[cfg(all(test, target_os = "macos"))]
#[path = "confinement/linux/rename.rs"]
mod rename;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use std::path::{Path as Exclusion, Path as Root};

#[cfg(target_os = "linux")]
use crate::fs::{Directory as Root, DirectoryExclusion as Exclusion};
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux;
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub use linux::{dispatch, unavailable};

#[cfg(all(
    feature = "test-support",
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[doc(hidden)]
pub use linux::dispatch_process_fixture;

#[cfg(all(
    target_os = "linux",
    not(any(target_arch = "x86_64", target_arch = "aarch64"))
))]
pub const fn unavailable() -> Option<&'static str> {
    Some("Linux shell restrictions unavailable on this architecture")
}

pub struct Profile<'a> {
    pub workspace: &'a Root,
    /// A private temporary directory enables writes there, in the workspace
    /// and in the additional directories. Without it all roots are read-only.
    pub scratch: Option<&'a Root>,
    pub additional: &'a [&'a Root],
    pub hidden: &'a Exclusion,
    pub protected: Option<&'a Exclusion>,
    pub hidden_names: &'a [&'a str],
    pub hidden_prefixes: &'a [&'a str],
    pub protected_names: &'a [&'a str],
    pub network: bool,
}

/// The first byte on the captured stdout pipe, consumed by the owner
/// before it can report a launched job or pass through command output.
pub const READY: u8 = b'R';

/// Reserved command-private directories can share a temporary parent
/// with the workspace or an additional writable root.
pub const SCRATCH_PREFIX: &str = "kuru-shell-";

impl Profile<'_> {
    /// Configure the native launcher for a command. The caller must keep
    /// the path reservations, provide null input and consume [`READY`].
    pub fn command(&self, source: &str) -> io::Result<Command> {
        #[cfg(target_os = "macos")]
        return macos::command(self, source);
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        return linux::command(self, source);
        #[cfg(all(
            target_os = "linux",
            not(any(target_arch = "x86_64", target_arch = "aarch64"))
        ))]
        {
            let _ = source;
            Err(io::ErrorKind::Unsupported.into())
        }
    }
}
