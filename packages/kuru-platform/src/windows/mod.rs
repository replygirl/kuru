//! Audited Windows interop. Public operations own their handles and allocations;
//! callers never supply unvalidated raw pointers or assume a PID grants ownership.

pub mod attached;
pub mod browser;
#[cfg(feature = "clipboard")]
pub(crate) mod clipboard;
pub mod console;
pub mod console_input;
pub(crate) mod credential_lock;
pub mod pipe;
pub mod process;
pub(crate) mod security;
