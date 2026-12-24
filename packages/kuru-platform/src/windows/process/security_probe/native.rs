//! Test-only Windows process security environment interop. ABI reference:
//! microsoft/mxc at 947f4f5f, process_container/common/secenv.rs.
//! The handles below require specific close functions, never CloseHandle.

use super::Attributes;
use std::{
    ffi::{CStr, c_void},
    io,
    mem::{size_of, transmute},
    num::NonZeroUsize,
    ptr,
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HANDLE, HMODULE},
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
};

type Support = unsafe extern "system" fn(*mut u64) -> i32;
type Version = unsafe extern "system" fn(u32, *mut u8, *mut u32) -> i32;
type Create = unsafe extern "system" fn(*const c_void, u32, u32, *mut HANDLE) -> i32;
type Close = unsafe extern "system" fn(HANDLE);
type Procedure = unsafe extern "system" fn() -> isize;

const SECURITY_ENVIRONMENT: u32 = 0x0002_0000 | 35;
const FS_DENY: u64 = 1;

fn unsupported(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, reason.into())
}

struct Module(NonZeroUsize);

impl Module {
    fn load() -> io::Result<Self> {
        let name: Vec<u16> = "processmodel.dll\0".encode_utf16().collect();
        // SAFETY: name is a terminated wide string. Restrict lookup to the
        // operating system directory, regardless of the fixture's cwd.
        let module =
            unsafe { LoadLibraryExW(name.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        NonZeroUsize::new(module as usize).map(Self).ok_or_else(|| {
            unsupported(format!(
                "system processmodel.dll: {}",
                io::Error::last_os_error()
            ))
        })
    }

    fn symbol(&self, name: &CStr) -> io::Result<Procedure> {
        // SAFETY: module remains loaded and name is a static terminated export.
        unsafe { GetProcAddress(self.0.get() as HMODULE, name.as_ptr().cast()) }
            .ok_or_else(|| unsupported(format!("system export {name:?} is unavailable")))
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: exactly one matching reference acquired by LoadLibraryExW.
        unsafe {
            FreeLibrary(self.0.get() as HMODULE);
        }
    }
}

fn succeeded(hr: i32, operation: &str) -> io::Result<()> {
    if hr < 0 {
        let error = format!("{operation} failed with HRESULT {hr:#010x}");
        return Err(match hr as u32 {
            0x8000_4001 | 0x8007_0032 | 0x8007_0078 => unsupported(error),
            _ => io::Error::other(error),
        });
    }
    Ok(())
}

fn require_support(available: u8, flags: u64) -> io::Result<()> {
    if available == 0 {
        return Err(unsupported(
            "process security environment version 1 unavailable",
        ));
    }
    if flags & FS_DENY == 0 {
        return Err(unsupported("native filesystem denial unavailable"));
    }
    Ok(())
}

pub(in super::super) struct Environment {
    // Stable address for UpdateProcThreadAttribute until after process creation.
    value: Box<NonZeroUsize>,
    close: Close,
    _module: Arc<Module>,
}

pub(super) struct Factory {
    module: Arc<Module>,
    create: Create,
    close: Close,
}

impl Factory {
    pub(super) fn discover() -> io::Result<Self> {
        let module = Module::load()?;
        // SAFETY: the exact named exports have the system ABI declared above.
        // Keep this module loaded until after the last call to close.
        let (support, version, create, close) = unsafe {
            (
                transmute::<Procedure, Support>(
                    module.symbol(c"QueryProcessSecurityEnvironmentSupport")?,
                ),
                transmute::<Procedure, Version>(
                    module.symbol(c"IsProcessSecurityEnvironmentVersionSupported")?,
                ),
                transmute::<Procedure, Create>(module.symbol(c"CreateProcessSecurityEnvironment")?),
                transmute::<Procedure, Close>(module.symbol(c"CloseProcessSecurityEnvironment")?),
            )
        };
        let (mut flags, mut available, mut minor) = (0, 0, 0);
        // SAFETY: outputs point to initialized, correctly typed local storage.
        succeeded(
            unsafe { support(&mut flags) },
            "query native environment support",
        )?;
        // SAFETY: both output pointers remain valid during this call.
        succeeded(
            unsafe { version(1, &mut available, &mut minor) },
            "query native environment schema",
        )?;
        require_support(available, flags)?;
        Ok(Self {
            module: Arc::new(module),
            create,
            close,
        })
    }

    pub(super) fn create(&self, bytes: &[u8]) -> io::Result<Environment> {
        let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
        let mut handle = ptr::null_mut();
        // SAFETY: the generated PSEC specification is retained for the call,
        // its length is exact and the output is an independent environment.
        succeeded(
            unsafe { (self.create)(bytes.as_ptr().cast(), length, 0, &mut handle) },
            "create native environment",
        )?;
        let value = NonZeroUsize::new(handle as usize)
            .ok_or_else(|| io::Error::other("missing environment handle"))?;
        Ok(Environment {
            value: Box::new(value),
            close: self.close,
            _module: Arc::clone(&self.module),
        })
    }
}

impl Environment {
    pub(in super::super) fn bind(&self, attributes: &Attributes) -> io::Result<()> {
        attributes.add(
            SECURITY_ENVIRONMENT,
            ptr::from_ref(self.value.as_ref()).cast(),
            size_of::<HANDLE>(),
        )
    }
}

impl Drop for Environment {
    fn drop(&mut self) {
        // SAFETY: this handle came from the same loaded DLL and we are its
        // sole owner. The process and Job fields retire before us.
        unsafe {
            (self.close)(self.value.get() as HANDLE);
        }
    }
}

#[test]
fn version_and_explicit_denial_are_both_required() {
    for (version, flags) in [(0, FS_DENY), (1, 0), (1, u64::MAX ^ FS_DENY)] {
        assert_eq!(
            require_support(version, flags).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
    }
    require_support(1, FS_DENY).unwrap();
    for code in [0x8000_4001_u32, 0x8007_0032, 0x8007_0078] {
        assert_eq!(
            succeeded(code as i32, "test").unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
    }
    assert_eq!(
        succeeded(-1, "test").unwrap_err().kind(),
        io::ErrorKind::Other
    );
}
