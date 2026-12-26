//! Desktop image transfer only. Call from a blocking worker after a local
//! gesture. No clipboard text, paths or native handles cross this boundary.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(windows)]
use crate::windows::clipboard as native;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as native;

#[derive(Clone, Copy)]
pub struct Limits {
    pub encoded: usize,
    pub bitmap: usize,
}

/// Owned bytes whose provenance selects the appropriate image decoder.
/// Deliberately has no Debug or serialization implementation.
pub enum Image {
    Encoded(Vec<u8>),
    #[cfg(target_os = "macos")]
    Tiff(Vec<u8>),
    #[cfg(windows)]
    Dib(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unavailable,
    TooLarge,
}

pub(crate) fn check(bytes: usize, limit: usize) -> Result<(), Error> {
    if bytes > limit || bytes > isize::MAX as usize {
        Err(Error::TooLarge)
    } else {
        Ok(())
    }
}

pub fn read(limits: Limits, cancelled: impl Fn() -> bool) -> Result<Image, Error> {
    if cancelled() {
        return Err(Error::Unavailable);
    }
    #[cfg(target_os = "linux")]
    return native::read(limits, &cancelled);
    #[cfg(not(target_os = "linux"))]
    native::read(limits)
}

#[cfg(feature = "test-support")]
pub use native::check_private_image;
