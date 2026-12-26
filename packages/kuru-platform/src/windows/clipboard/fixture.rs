//! This runs in a dedicated one-test binary. Establish a fresh station,
//! desktop and window before touching any clipboard, including for reads.
use super::*;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{GENERIC_ALL, GlobalFree},
    System::{
        DataExchange::{EmptyClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc},
        Ole::CF_DIBV5,
        StationsAndDesktops::*,
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::{CWF_CREATE_ONLY, CreateWindowExW, DestroyWindow, HWND_MESSAGE},
};

/// The calling thread must have this station's clipboard open.
unsafe fn publish(format: u32, bytes: &[u8]) {
    // SAFETY: the block is large enough for the copy and unlocked before the
    // clipboard takes it. It is freed here only if the clipboard refuses it.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len());
        assert!(!handle.is_null());
        let data = GlobalLock(handle);
        assert!(!data.is_null());
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast::<u8>(), bytes.len());
        GlobalUnlock(handle);
        if SetClipboardData(format, handle).is_null() {
            GlobalFree(handle);
            panic!("could not publish the private image");
        }
    }
}

/// One 32-bit pixel under a header of the given size.
fn bitmap(header: u32, pixel: [u8; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in [header, 1, 1, 1 | (32 << 16), 0, 4] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.resize(header as usize, 0);
    bytes.extend(pixel);
    bytes
}

pub fn check_private_image(png: &[u8]) {
    let name: Vec<u16> = format!("Kuru-{}\0", uuid::Uuid::new_v4())
        .encode_utf16()
        .collect();
    // SAFETY: CWF_CREATE_ONLY prevents attaching to an existing station.
    // All names are live NUL-terminated strings, handles are checked before
    // use and the temporary station is removed after restoring both bindings.
    unsafe {
        let previous = GetProcessWindowStation();
        let previous_desktop = GetThreadDesktop(GetCurrentThreadId());
        assert!(!previous.is_null() && !previous_desktop.is_null());
        let station = CreateWindowStationW(name.as_ptr(), CWF_CREATE_ONLY, GENERIC_ALL, null());
        assert!(!station.is_null() && station != previous);
        assert_ne!(SetProcessWindowStation(station), 0);
        // The borrowed station handle need not have the same numeric value
        // as the owner. Verify the fresh name before any clipboard call.
        let mut current = vec![0u16; name.len()];
        let mut needed = 0;
        assert_ne!(
            GetUserObjectInformationW(
                GetProcessWindowStation(),
                UOI_NAME,
                current.as_mut_ptr().cast(),
                std::mem::size_of_val(current.as_slice()) as u32,
                &mut needed,
            ),
            0
        );
        assert_eq!(current, name);
        let desktop = CreateDesktopW(w!("Kuru"), null(), null(), 0, GENERIC_ALL, null());
        assert!(!desktop.is_null());
        assert_ne!(SetThreadDesktop(desktop), 0);
        let owner = CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!owner.is_null());
        let limits = Limits {
            encoded: 4096,
            bitmap: 4096,
        };
        assert!(matches!(read(limits), Err(Error::Unavailable)));
        let clipboard = Clipboard::open(owner).unwrap();
        assert_ne!(EmptyClipboard(), 0);
        let format = RegisterClipboardFormatW(w!("PNG"));
        assert_ne!(format, 0);
        publish(format, png);
        drop(clipboard);
        assert!(matches!(read(limits),Ok(Image::Encoded(bytes)) if bytes.starts_with(png)));
        assert!(matches!(
            read(Limits {
                encoded: 1,
                ..limits
            }),
            Err(Error::TooLarge)
        ));

        // Without an encoded image, the plain bitmap is used even if a source
        // offers the one with an alpha channel first.
        let plain = bitmap(40, [0, 0, 255, 0]);
        let clipboard = Clipboard::open(owner).unwrap();
        assert_ne!(EmptyClipboard(), 0);
        publish(u32::from(CF_DIBV5), &bitmap(124, [255, 0, 0, 0]));
        publish(u32::from(CF_DIB), &plain);
        drop(clipboard);
        assert!(matches!(read(limits), Ok(Image::Dib(bytes)) if bytes.starts_with(&plain)));

        assert_ne!(DestroyWindow(owner), 0);
        assert_ne!(SetProcessWindowStation(previous), 0);
        assert_ne!(SetThreadDesktop(previous_desktop), 0);
        assert_ne!(CloseDesktop(desktop), 0);
        assert_ne!(CloseWindowStation(station), 0);
    }
}
