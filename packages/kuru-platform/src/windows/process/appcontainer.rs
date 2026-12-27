//! A launch-scoped Windows package token. No existing identity is reused.
//! Remove Windows' automatically writable package storage before releasing user source.
use super::{Attributes, invalid, wide};
use crate::windows::security::{bounded_sid, current_user_sid};
use std::{
    ffi::c_void,
    io,
    mem::{offset_of, size_of},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{
        Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
            SDDL_REVISION_1,
        },
        DeriveCapabilitySidsFromName, EqualSid, GetTokenInformation, SECURITY_CAPABILITIES,
        SID_AND_ATTRIBUTES, TOKEN_APPCONTAINER_INFORMATION, TOKEN_DUPLICATE, TOKEN_GROUPS,
        TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TokenAppContainerSid, TokenCapabilities,
        TokenIsAppContainer,
    },
    System::{
        JobObjects::IsProcessInJob,
        SystemServices::SE_GROUP_ENABLED,
        Threading::{
            OpenProcessToken, PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, ResumeThread, TerminateProcess,
        },
        WindowsProgramming::PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT,
    },
};

#[cfg(test)]
mod tests;

struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: only LocalFree-owned allocations from the SID and
        // security descriptor conversion APIs below reach this type.
        unsafe { LocalFree(self.0) };
    }
}

fn capability(name: &str) -> io::Result<Local> {
    let name = wide(name.as_ref())?;
    let (mut groups, mut capabilities) = (ptr::null_mut(), ptr::null_mut());
    let (mut ng, mut nc) = (0, 0);
    // SAFETY: input is NUL-terminated and both array/count pairs are writable.
    if unsafe {
        DeriveCapabilitySidsFromName(
            name.as_ptr(),
            &mut groups,
            &mut ng,
            &mut capabilities,
            &mut nc,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let take = |base: *mut *mut c_void, count: u32| {
        let _array = Local(base.cast());
        (0..count as usize)
            // SAFETY: the system returned count independently owned SIDs.
            // The pointer array stays live for the entire iteration.
            .map(|i| Local(unsafe { *base.add(i) }))
            .collect::<Vec<_>>()
    };
    drop(take(groups, ng));
    let mut result = take(capabilities, nc);
    if result.len() != 1 {
        return Err(invalid("unexpected capability count"));
    }
    Ok(result.remove(0))
}

fn hresult(operation: &str, code: i32) -> io::Result<()> {
    if code != 0 {
        return Err(io::Error::other(format!("{operation}: {code:#x}")));
    }
    Ok(())
}

/// Initial package storage belongs only to the fixed PowerShell bootstrap.
/// The owner must verify removal before sending user source.
pub struct BootstrapStorage {
    name: Vec<u16>,
    // The caller owns the registration even if SID or folder lookup fails.
    root: Option<std::path::PathBuf>,
}

impl BootstrapStorage {
    pub(super) fn root(&self) -> io::Result<&std::path::Path> {
        self.root
            .as_deref()
            .ok_or_else(|| invalid("Windows package folder unavailable"))
    }

    pub(super) fn local_app_data(&self) -> io::Result<&std::path::Path> {
        self.root()?
            .parent()
            .filter(|p| {
                p.file_name()
                    .is_some_and(|c| c.eq_ignore_ascii_case("Packages"))
            })
            .and_then(std::path::Path::parent)
            .ok_or_else(|| invalid("unexpected Windows package hierarchy"))
    }

    pub fn retire(&mut self) -> io::Result<()> {
        self.close()?;
        if let Some(root) = &self.root
            && root.try_exists()?
        {
            return Err(invalid("Windows left the package storage available"));
        }
        Ok(())
    }
}

pub(super) struct Identity {
    sid: String,
    internet: bool,
}

impl Identity {
    pub(super) fn create(
        internet: bool,
        owner: &mut Option<BootstrapStorage>,
    ) -> io::Result<(Self, &BootstrapStorage)> {
        use windows_sys::Win32::{
            Security::{
                Authorization::ConvertSidToStringSidW,
                FreeSid,
                Isolation::{CreateAppContainerProfile, GetAppContainerFolderPath},
            },
            System::Com::CoTaskMemFree,
        };
        if owner.is_some() {
            return Err(invalid("Windows package already registered"));
        }
        let label = format!("kuru.shell.{}", uuid::Uuid::new_v4().simple());
        let name = wide(label.as_ref())?;
        let mut raw = ptr::null_mut();
        // SAFETY: the inputs are a fresh terminated name and an empty
        // capability array. Only S_OK grants us ownership of the profile.
        hresult("CreateAppContainerProfile", unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                ptr::null(),
                0,
                &mut raw,
            )
        })?;
        let storage = owner.insert(BootstrapStorage { name, root: None });
        let mut text = ptr::null_mut();
        // SAFETY: the fresh package SID is live throughout the conversion,
        // which transfers its own independent string on success.
        let converted = unsafe { ConvertSidToStringSidW(raw, &mut text) };
        let error = io::Error::last_os_error();
        // SAFETY: this is the SID returned by CreateAppContainerProfile.
        unsafe { FreeSid(raw) };
        if converted == 0 {
            return Err(error);
        }
        let _string = Local(text.cast());
        let mut folder = ptr::null_mut();
        // SAFETY: text remains live. Windows returns a terminated path in
        // a COM task allocation on success.
        hresult("GetAppContainerFolderPath", unsafe {
            GetAppContainerFolderPath(text, &mut folder)
        })?;
        // SAFETY: both outputs are terminated UTF-16 strings retained here.
        let (sid, path) = unsafe { (copy_string(text), copy_string(folder)) };
        // SAFETY: release the one allocation from GetAppContainerFolderPath.
        unsafe { CoTaskMemFree(folder.cast()) };
        let path = std::path::PathBuf::from(path?);
        let root = path
            .ancestors()
            .find(|p| {
                p.file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&label))
            })
            .ok_or_else(|| invalid("unexpected Windows package storage location"))?;
        storage.root = Some(root.to_owned());
        Ok((
            Self {
                sid: sid?,
                internet,
            },
            storage,
        ))
    }
}

impl BootstrapStorage {
    fn close(&mut self) -> io::Result<()> {
        if !self.name.is_empty() {
            // SAFETY: only a newly created profile can hold this name.
            hresult("DeleteAppContainerProfile", unsafe {
                windows_sys::Win32::Security::Isolation::DeleteAppContainerProfile(
                    self.name.as_ptr(),
                )
            })?;
            self.name.clear();
        }
        Ok(())
    }
}

impl Drop for BootstrapStorage {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

#[test]
fn package_cleanup_keeps_the_registration_without_a_resolved_folder() -> io::Result<()> {
    let mut owner = None;
    Identity::create(false, &mut owner)?;
    assert!(Identity::create(false, &mut owner).is_err());
    let mut storage = owner.unwrap();
    // Simulate the state before the folder query has succeeded, retaining
    // the actual path outside the owner as an independent cleanup witness.
    let path = storage.root.take().unwrap();
    assert!(!storage.name.is_empty() && storage.local_app_data().is_err());
    storage.retire()?;
    assert!(storage.name.is_empty() && !path.try_exists()?);
    Ok(())
}

unsafe fn copy_string(start: *const u16) -> io::Result<String> {
    let mut n = 0;
    // SAFETY: callers hold a system-allocated terminated string.
    unsafe {
        while *start.add(n) != 0 {
            n += 1;
        }
        String::from_utf16(std::slice::from_raw_parts(start, n))
            .map_err(|_| invalid("invalid profile string"))
    }
}

fn parse_sid(value: &str) -> io::Result<Local> {
    let mut raw = ptr::null_mut();
    let text = wide(value.as_ref())?;
    // SAFETY: text is NUL-terminated and raw is a writable SID slot.
    if unsafe { ConvertStringSidToSidW(text.as_ptr(), &mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Local(raw))
}

impl Identity {
    pub(super) fn prepare(self) -> io::Result<Launch> {
        let sid = parse_sid(&self.sid)?;
        // Stock PowerShell needs registry reads, event registration and COM.
        // Never grant credentials, private networks or listening capability.
        let mut capabilities = vec![
            capability("registryRead")?,
            capability("lpacInstrumentation")?,
            capability("lpacCom")?,
        ];
        if self.internet {
            // SECURITY_CAPABILITY_INTERNET_CLIENT.
            capabilities.push(parse_sid("S-1-15-3-1")?);
        }
        let mut entries: Vec<_> = capabilities
            .iter()
            .map(|c| SID_AND_ATTRIBUTES {
                Sid: c.0,
                Attributes: SE_GROUP_ENABLED as u32,
            })
            .collect();
        Ok(Launch {
            descriptor: SECURITY_CAPABILITIES {
                AppContainerSid: sid.0,
                Capabilities: entries.as_mut_ptr(),
                CapabilityCount: entries.len() as u32,
                Reserved: 0,
            },
            policy: PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT,
            sid,
            identity: self,
            capabilities,
            _entries: entries,
        })
    }
}

/// All referenced storage lives from attribute setup through CreateProcessW.
pub(super) struct Launch {
    descriptor: SECURITY_CAPABILITIES,
    policy: u32,
    sid: Local,
    identity: Identity,
    capabilities: Vec<Local>,
    _entries: Vec<SID_AND_ATTRIBUTES>,
}

/// Test the policy that matters on the actual token. Windows can reject
/// a user-mode TokenIsLessPrivilegedAppContainer query with error 87.
/// A package grant must work, and a grant to All Application Packages
/// alone must be ineffective for the opted-out token. No ACL is installed.
fn verify_access(token: &OwnedHandle, package: &str) -> io::Result<()> {
    use windows_sys::Win32::Security::{
        AccessCheck, DuplicateToken, GENERIC_MAPPING, SecurityIdentification,
    };
    let mut handle = ptr::null_mut();
    // SAFETY: the primary token is live. DuplicateToken creates an
    // identification token for AccessCheck, never installed on a thread.
    if unsafe { DuplicateToken(token.as_raw_handle(), SecurityIdentification, &mut handle) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the successful call transferred one token handle.
    let token = unsafe { OwnedHandle::from_raw_handle(handle) };
    let user = current_user_sid()?;
    for (group, allowed) in [(package, true), ("AC", false)] {
        let text = format!("O:SYG:SYD:(A;;0x1;;;{user})(A;;0x1;;;{group})");
        let text = wide(text.as_ref())?;
        let mut raw = ptr::null_mut();
        // SAFETY: the descriptor uses only system SIDs, the string is
        // terminated and the result is released by LocalFree.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut raw,
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let descriptor = Local(raw);
        let map = GENERIC_MAPPING {
            GenericRead: 1,
            GenericWrite: 2,
            GenericExecute: 4,
            GenericAll: 7,
        };
        let mut buffer = [0usize; 64];
        let mut length = std::mem::size_of_val(&buffer) as u32;
        let (mut mask, mut granted) = (0, 0);
        // SAFETY: the descriptor, identification token and mapping remain
        // live. The aligned privilege buffer advertises its exact capacity.
        // A failed API call never counts as a successful denial.
        if unsafe {
            AccessCheck(
                descriptor.0,
                token.as_raw_handle(),
                1,
                &map,
                buffer.as_mut_ptr().cast(),
                &mut length,
                &mut mask,
                &mut granted,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        if (granted != 0) != allowed || mask != u32::from(allowed) {
            return Err(invalid(if group == "AC" {
                "unexpected All Application Packages access"
            } else {
                "package access control failed"
            }));
        }
    }
    Ok(())
}

impl Launch {
    /// The Job list is installed by CreateProcessW. Check both resulting
    /// properties on the retained process before even the bootstrap can run.
    pub(super) fn resume(
        &self,
        process: &OwnedHandle,
        thread: &OwnedHandle,
        job: Option<&OwnedHandle>,
    ) -> io::Result<()> {
        let checked = self.verify(process, job).and_then(|()| {
            // SAFETY: creation returned the suspended primary thread and we
            // still own the handle. Require exactly one outstanding suspend.
            if unsafe { ResumeThread(thread.as_raw_handle()) } == 1 {
                Ok(())
            } else {
                Err(invalid("cannot resume isolated process"))
            }
        });
        if checked.is_err() {
            // SAFETY: target the retained process directly even if its
            // membership in the Job could not be established. The owner
            // must still confirm root exit and Job quiescence.
            if unsafe { TerminateProcess(process.as_raw_handle(), 1) } == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        checked
    }

    fn verify(&self, process: &OwnedHandle, job: Option<&OwnedHandle>) -> io::Result<()> {
        let job = job.ok_or_else(|| invalid("isolated process needs an owned Job"))?;
        let mut member = 0;
        // SAFETY: the process and Job handles are live and member is writable.
        if unsafe { IsProcessInJob(process.as_raw_handle(), job.as_raw_handle(), &mut member) } == 0
            || member == 0
        {
            return Err(invalid("isolated process did not enter the owned Job"));
        }
        let mut raw = ptr::null_mut();
        // SAFETY: the process is retained and raw is a writable token slot.
        if unsafe {
            OpenProcessToken(
                process.as_raw_handle(),
                TOKEN_QUERY | TOKEN_DUPLICATE,
                &mut raw,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: successful OpenProcessToken transferred one new handle.
        let token = unsafe { OwnedHandle::from_raw_handle(raw) };
        // Fixed, pointer-aligned storage suffices for the short, fixed set of
        // capabilities issued here. The query fails on a larger token. Never
        // move the storage while any of its internal pointers are in use.
        let mut data = [0usize; 256];
        let read = |data: &mut [usize; 256], kind: TOKEN_INFORMATION_CLASS, minimum| {
            let mut used = 0;
            let size = std::mem::size_of_val(data) as u32;
            // SAFETY: data points to size writable bytes, the token stays live
            // and the returned length is checked before reading any fields.
            if unsafe {
                GetTokenInformation(
                    token.as_raw_handle(),
                    kind,
                    data.as_mut_ptr().cast(),
                    size,
                    &mut used,
                )
            } == 0
            {
                let error = io::Error::last_os_error();
                return Err(io::Error::other(format!(
                    "GetTokenInformation({kind}): {error}"
                )));
            }
            if used > size || (used as usize) < minimum {
                return Err(invalid("invalid token information length"));
            }
            Ok(used as usize)
        };
        read(&mut data, TokenIsAppContainer, size_of::<u32>())?;
        // SAFETY: a successful query returned an aligned DWORD.
        if unsafe { *data.as_ptr().cast::<u32>() } == 0 {
            return Err(invalid("the process has no AppContainer token"));
        }
        let size = read(
            &mut data,
            TokenAppContainerSid,
            size_of::<TOKEN_APPCONTAINER_INFORMATION>(),
        )?;
        // SAFETY: the aligned header and its SID are in this exact query result.
        let sid =
            unsafe { (*data.as_ptr().cast::<TOKEN_APPCONTAINER_INFORMATION>()).TokenAppContainer };
        // SAFETY: data still owns the live buffer checked by read above.
        unsafe { bounded_sid(sid, data.as_ptr().cast(), size)? };
        // SAFETY: both SIDs were validated and are still retained.
        if unsafe { EqualSid(sid, self.sid.0) } == 0 {
            return Err(invalid("isolated process changed package identity"));
        }
        verify_access(&token, &self.identity.sid)
            .map_err(|e| io::Error::other(format!("package access: {e}")))?;

        let start = offset_of!(TOKEN_GROUPS, Groups);
        let count = self.capabilities.len();
        let size = read(
            &mut data,
            TokenCapabilities,
            start + count * size_of::<SID_AND_ATTRIBUTES>(),
        )?;
        // SAFETY: TOKEN_GROUPS starts with an aligned DWORD GroupCount. The
        // validated size includes the entire expected variable-length array.
        if unsafe { *data.as_ptr().cast::<u32>() } as usize != count {
            return Err(invalid("unexpected number of process capabilities"));
        }
        // SAFETY: start is the native array offset and the query filled this
        // entire range in aligned, retained storage.
        let groups = unsafe {
            std::slice::from_raw_parts(
                data.as_ptr()
                    .cast::<u8>()
                    .add(start)
                    .cast::<SID_AND_ATTRIBUTES>(),
                count,
            )
        };
        for group in groups {
            // SAFETY: no new query can invalidate the backing storage here.
            unsafe { bounded_sid(group.Sid, data.as_ptr().cast(), size)? };
        }
        for expected in &self.capabilities {
            if !groups.iter().any(|group| {
                group.Attributes & SE_GROUP_ENABLED as u32 != 0
                    // SAFETY: the system SID and the checked token SID are live.
                    && unsafe { EqualSid(expected.0, group.Sid) } != 0
            }) {
                return Err(invalid("missing requested process capability"));
            }
        }
        Ok(())
    }

    pub(super) fn bind(&self, attributes: &Attributes) -> io::Result<()> {
        attributes.add(
            PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
            ptr::from_ref(&self.policy).cast(),
            size_of::<u32>(),
        )?;
        attributes.add(
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            ptr::from_ref(&self.descriptor).cast(),
            size_of::<SECURITY_CAPABILITIES>(),
        )
    }
}
