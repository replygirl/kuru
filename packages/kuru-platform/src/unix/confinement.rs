//! Native restrictions for an owner-managed command. The domain supplies
//! retained paths and protected components. The process group still owns
//! the pipes, launch, cancellation and eventual reap.

use std::{io, path::Path, process::Command};

mod macos;

pub struct Profile<'a> {
    pub workspace: &'a Path,
    /// A private temporary directory enables writes there, in the workspace
    /// and in the additional directories. Without it all roots are read-only.
    pub scratch: Option<&'a Path>,
    pub additional: &'a [&'a Path],
    pub hidden: &'a Path,
    pub protected: Option<&'a Path>,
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
        macos::command(self, source)
    }
}
