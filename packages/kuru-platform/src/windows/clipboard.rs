//! Return a copy only while the calling thread owns the open clipboard
//! and its memory is locked. Windows owns every handle read from it.
use crate::clipboard::{Error, Image, Limits, check};
use std::ptr::null_mut;
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::{
            DataExchange::{
                CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::CF_DIB,
        },
    },
    core::w,
};

struct Clipboard;

impl Clipboard {
    fn open(owner: HWND) -> Result<Self, Error> {
        // SAFETY: owner is null for readers or our fixture's live window.
        if unsafe { OpenClipboard(owner) } == 0 {
            return Err(Error::Unavailable);
        }
        Ok(Self)
    }

    fn copy(&self, format: u32, limit: usize) -> Result<Option<Vec<u8>>, Error> {
        // SAFETY: all requested formats use HGLOBAL. A successful open
        // prevents replacement until we release the clipboard.
        let handle = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            return Ok(None);
        }
        // SAFETY: the non-null handle is borrowed from the open clipboard.
        let size = unsafe { GlobalSize(handle) };
        check(size, limit)?;
        if size == 0 {
            return Err(Error::Unavailable);
        }
        let mut bytes = vec![0u8; size];
        // SAFETY: both buffers are valid for size bytes and disjoint.
        // The source cannot move until the matching GlobalUnlock below.
        unsafe {
            let source = GlobalLock(handle);
            if source.is_null() {
                return Err(Error::Unavailable);
            }
            std::ptr::copy_nonoverlapping(source.cast::<u8>(), bytes.as_mut_ptr(), size);
            GlobalUnlock(handle);
        }
        Ok(Some(bytes))
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: a successful open is paired on this same thread.
        unsafe {
            CloseClipboard();
        }
    }
}

pub(crate) fn read(limits: Limits) -> Result<Image, Error> {
    let clipboard = Clipboard::open(null_mut())?;
    for name in [
        w!("PNG"),
        w!("image/png"),
        w!("image/jpeg"),
        w!("image/webp"),
        w!("image/gif"),
    ] {
        // SAFETY: each name is a static NUL-terminated wide string.
        let format = unsafe { RegisterClipboardFormatW(name) };
        if format != 0
            && let Some(bytes) = clipboard.copy(format, limits.encoded)?
        {
            return Ok(Image::Encoded(bytes));
        }
    }
    // Windows converts every clipboard bitmap to CF_DIB on request. Never ask
    // for CF_DIBV5: a bitmap converted to it can declare an alpha channel that
    // its source never filled, which would make the picture transparent.
    clipboard
        .copy(u32::from(CF_DIB), limits.bitmap)?
        .map(Image::Dib)
        .ok_or(Error::Unavailable)
}

#[cfg(feature = "test-support")]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "the private desktop fixture asserts clipboard availability"
)]
mod fixture;
#[cfg(feature = "test-support")]
pub use fixture::check_private_image;
