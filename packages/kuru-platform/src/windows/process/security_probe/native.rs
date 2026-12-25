//! Test-only Windows process security environment interop. ABI reference:
//! microsoft/mxc at 947f4f5f, process_container/common/secenv.rs.
//! The handles below require specific close functions, never CloseHandle.

use super::Attributes;
use std::{
    ffi::{CStr, c_void},
    io,
    mem::{size_of, transmute},
    num::NonZeroUsize,
    os::windows::io::{AsRawHandle, OwnedHandle},
    ptr,
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{ERROR_NOT_SUPPORTED, FreeLibrary, HANDLE, HMODULE},
    System::{
        JobObjects::AssignProcessToJobObject,
        LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        Threading::{CREATE_SUSPENDED, ResumeThread, TerminateProcess},
    },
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

pub(in super::super) const SUSPENDED: u32 = CREATE_SUSPENDED;

/// Put a suspended process in the owned Job, then let it run.
///
/// Windows starts a process that has a security environment in a Job of its
/// own. It discards a requested Job list without an error, so terminating the
/// owned Job would stop nothing. Joining before the first instruction keeps
/// every descendant in the Job too. A process that cannot join never runs.
pub(in super::super) fn own(
    process: &OwnedHandle,
    thread: &OwnedHandle,
    job: Option<&OwnedHandle>,
) -> io::Result<()> {
    let job = job.map_or(ptr::null_mut(), AsRawHandle::as_raw_handle);
    // SAFETY: the process, its primary thread and the Job are retained live
    // handles. A null Job fails the call.
    let running = unsafe {
        AssignProcessToJobObject(job, process.as_raw_handle()) != 0
            && ResumeThread(thread.as_raw_handle()) != u32::MAX
    };
    if running {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    // SAFETY: the retained handle names the process that never ran.
    unsafe { TerminateProcess(process.as_raw_handle(), 1) };
    Err(error)
}

struct Module(NonZeroUsize);

impl Module {
    fn load(name: &str) -> io::Result<Self> {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: wide is a terminated wide string. Restrict lookup to the
        // operating system directory, regardless of the fixture's cwd.
        let module =
            unsafe { LoadLibraryExW(wide.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        NonZeroUsize::new(module as usize)
            .map(Self)
            .ok_or_else(|| unsupported(format!("system {name}: {}", io::Error::last_os_error())))
    }

    fn symbol(&self, name: &CStr) -> io::Result<Procedure> {
        // SAFETY: module remains loaded and name is a static terminated export.
        unsafe { GetProcAddress(self.0.get() as HMODULE, name.as_ptr().cast()) }
            .ok_or_else(|| unsupported(format!("system export {name:?} is unavailable")))
    }

    fn symbols(&self, [a, b, c, d]: [&CStr; 4]) -> io::Result<[Procedure; 4]> {
        Ok([
            self.symbol(a)?,
            self.symbol(b)?,
            self.symbol(c)?,
            self.symbol(d)?,
        ])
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

/// The four entry points of one loaded module.
#[derive(Clone, Copy)]
struct Exports {
    support: Support,
    version: Version,
    create: Create,
    close: Close,
}

/// In the field order of [`Exports`].
const EXPORTS: [&CStr; 4] = [
    c"QueryProcessSecurityEnvironmentSupport",
    c"IsProcessSecurityEnvironmentVersionSupported",
    c"CreateProcessSecurityEnvironment",
    c"CloseProcessSecurityEnvironment",
];

impl Exports {
    /// # Safety
    /// Each procedure must have the system ABI declared for its field, in the
    /// order of [`EXPORTS`].
    unsafe fn declare([support, version, create, close]: [Procedure; 4]) -> Self {
        // SAFETY: the caller supplies each procedure with its declared type.
        unsafe {
            Self {
                support: transmute::<Procedure, Support>(support),
                version: transmute::<Procedure, Version>(version),
                create: transmute::<Procedure, Create>(create),
                close: transmute::<Procedure, Close>(close),
            }
        }
    }
}

pub(super) struct Factory {
    module: Arc<Module>,
    create: Create,
    close: Close,
}

impl Factory {
    pub(super) fn discover() -> io::Result<Self> {
        let module = Module::load("processmodel.dll")?;
        // SAFETY: the exact named exports have the system ABI declared above.
        let exports = unsafe { Exports::declare(module.symbols(EXPORTS)?) };
        Self::admit(module, exports)
    }

    // Keep the module loaded until after the last call to close.
    fn admit(module: Module, exports: Exports) -> io::Result<Self> {
        let (mut flags, mut available, mut minor) = (0, 0, 0);
        // SAFETY: outputs point to initialized, correctly typed local storage.
        succeeded(
            unsafe { (exports.support)(&mut flags) },
            "query native environment support",
        )?;
        // SAFETY: both output pointers remain valid during this call.
        succeeded(
            unsafe { (exports.version)(1, &mut available, &mut minor) },
            "query native environment schema",
        )?;
        require_support(available, flags)?;
        Ok(Self {
            module: Arc::new(module),
            create: exports.create,
            close: exports.close,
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

/// Stand-ins with the declared system ABI. They check the arguments that the
/// native contract fixes, on hosts that lack the real exports.
mod stand_in {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const HANDLE_VALUE: usize = 0x5345_4300;
    static CLOSED: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "system" fn denial(flags: *mut u64) -> i32 {
        // SAFETY: the caller passes writable storage for one u64.
        unsafe { *flags = FS_DENY };
        0
    }

    unsafe extern "system" fn no_denial(_: *mut u64) -> i32 {
        0
    }

    unsafe extern "system" fn first(schema: u32, available: *mut u8, _: *mut u32) -> i32 {
        // SAFETY: the caller passes writable storage for one byte.
        unsafe { *available = u8::from(schema == 1) };
        0
    }

    unsafe extern "system" fn create(
        bytes: *const c_void,
        length: u32,
        flags: u32,
        handle: *mut HANDLE,
    ) -> i32 {
        // SAFETY: the caller passes `length` readable bytes and handle storage.
        unsafe {
            if flags != 0
                || std::slice::from_raw_parts(bytes.cast::<u8>(), length as usize) != b"PSEC"
            {
                return -1;
            }
            *handle = HANDLE_VALUE as HANDLE;
        }
        0
    }

    unsafe extern "system" fn no_handle(_: *const c_void, _: u32, _: u32, _: *mut HANDLE) -> i32 {
        0
    }

    unsafe extern "system" fn close(handle: HANDLE) {
        CLOSED.fetch_add(handle as usize, Ordering::SeqCst);
    }

    #[test]
    fn discovery_creation_binding_and_close_follow_the_native_contract() -> io::Result<()> {
        let kind = |result: io::Result<Factory>| result.err().map(|error| error.kind());
        let system = || Module::load("kernel32.dll");
        let absent = Module::load("kuru-absent-module.dll").err().unwrap();
        assert_eq!(absent.kind(), io::ErrorKind::Unsupported);
        assert!(absent.to_string().contains("kuru-absent-module.dll"));
        // A real system module resolves its own exports and refuses these.
        system()?.symbols([c"GetTickCount", c"GetACP", c"GetOEMCP", c"FreeLibrary"])?;
        let missing = system()?.symbols(EXPORTS).err().unwrap();
        assert_eq!(missing.kind(), io::ErrorKind::Unsupported);

        // SAFETY: each stand-in has the type declared for its field.
        let exports = unsafe {
            Exports::declare([
                transmute::<Support, Procedure>(denial),
                transmute::<Version, Procedure>(first),
                transmute::<Create, Procedure>(create),
                transmute::<Close, Procedure>(close),
            ])
        };
        let support = no_denial;
        assert_eq!(
            kind(Factory::admit(system()?, Exports { support, ..exports })),
            Some(io::ErrorKind::Unsupported)
        );
        let create = no_handle;
        let empty = Factory::admit(system()?, Exports { create, ..exports })?;
        let error = empty.create(b"PSEC").err().unwrap();
        assert!(error.to_string().contains("missing environment handle"));

        let factory = Factory::admit(system()?, exports)?;
        assert!(factory.create(b"other").is_err());
        let environment = factory.create(b"PSEC")?;
        drop(factory);
        // The system checks the attribute number when it is added, so a host
        // without the facility refuses it here, before any process exists.
        let attributes = Attributes::new(1)?;
        if let Err(error) = environment.bind(&attributes) {
            assert_eq!(error.raw_os_error(), Some(ERROR_NOT_SUPPORTED as i32));
        }
        drop(attributes);
        // Only the created handle is closed, once, with its environment.
        assert_eq!(CLOSED.load(Ordering::SeqCst), 0);
        drop(environment);
        assert_eq!(CLOSED.load(Ordering::SeqCst), HANDLE_VALUE);
        Ok(())
    }
}
