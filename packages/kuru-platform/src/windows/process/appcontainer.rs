//! A launch-scoped Windows package token. No existing identity is reused.
//! Testing alone grants this identity rights to any file.
use super::{Attributes, invalid, wide};
use crate::windows::security::bounded_sid;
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
        Authorization::ConvertStringSidToSidW, DeriveCapabilitySidsFromName, EqualSid,
        GetTokenInformation, SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES,
        TOKEN_APPCONTAINER_INFORMATION, TOKEN_DUPLICATE, TOKEN_GROUPS, TOKEN_INFORMATION_CLASS,
        TOKEN_QUERY, TokenAppContainerSid, TokenCapabilities, TokenIsAppContainer,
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
use {
    crate::windows::security::current_user_sid,
    std::path::Path,
    windows_sys::Win32::Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        DACL_SECURITY_INFORMATION, LABEL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
        SetFileSecurityW,
    },
};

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

/// Windows owns the storage layout and identity for this one test profile.
/// Never adopt an existing profile, even on a name collision.
pub(super) struct Registration {
    name: Vec<u16>,
}

fn hresult(operation: &str, code: i32) -> io::Result<()> {
    if code != 0 {
        return Err(io::Error::other(format!("{operation}: {code:#x}")));
    }
    Ok(())
}

impl Registration {
    pub(super) fn create(
        less_privileged: bool,
    ) -> io::Result<(Self, Identity, std::path::PathBuf)> {
        use windows_sys::Win32::{
            Security::{
                Authorization::ConvertSidToStringSidW,
                FreeSid,
                Isolation::{CreateAppContainerProfile, GetAppContainerFolderPath},
            },
            System::Com::CoTaskMemFree,
        };
        let label = format!("kuru.test.{}", uuid::Uuid::new_v4().simple());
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
        let registration = Self { name };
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
            .ok_or_else(|| invalid("unexpected test profile storage location"))?;
        Ok((
            registration,
            Identity {
                sid: sid?,
                retire: None,
                less_privileged,
            },
            root.to_owned(),
        ))
    }

    pub(super) fn close(&mut self) -> io::Result<()> {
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

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = self.close();
    }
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

pub(super) struct Identity {
    sid: String,
    less_privileged: bool,
    pub(super) retire: Option<Registration>,
}

impl Identity {
    pub(super) fn unique(less_privileged: bool) -> Self {
        // An AppContainer SID has seven package subauthorities. This
        // synthetic package is deliberately unrelated to any installed app.
        let mut sid = String::from("S-1-15-2");
        let bytes = [
            uuid::Uuid::new_v4().into_bytes(),
            uuid::Uuid::new_v4().into_bytes(),
        ];
        for [a, b, c, d] in bytes.as_flattened().as_chunks::<4>().0.iter().take(7) {
            let v = u32::from_le_bytes([*a, *b, *c, *d]);
            sid.push_str(&format!("-{v}"));
        }
        Self {
            sid,
            less_privileged,
            retire: None,
        }
    }

    /// Grant only on controlled objects created by the test. No ACL
    /// inheritance changes reach the existing project or home directory.
    #[cfg(test)]
    pub(super) fn grant(&self, target: &Path, write: bool) -> io::Result<()> {
        let user = current_user_sid()?;
        let access = if write { "OICI;FA" } else { ";FRFX" };
        let sddl = format!(
            "D:P(A;OICI;FA;;;{user})(A;OICI;0x0;;;OW)(A;{access};;;{})S:(ML;OICI;NW;;;LW)",
            self.sid
        );
        let encoded = wide(sddl.as_ref())?;
        let mut raw = ptr::null_mut();
        // SAFETY: the NUL-terminated descriptor has two generated identities
        // and fixed masks. The returned allocation is released by LocalFree.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                encoded.as_ptr(),
                SDDL_REVISION_1,
                &mut raw,
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let descriptor = Local(raw);
        let path = wide(target.as_os_str())?;
        // SAFETY: the controlled target name is NUL-terminated. The descriptor
        // is unchanged and live until after SetFileSecurityW returns.
        if unsafe {
            SetFileSecurityW(
                path.as_ptr(),
                DACL_SECURITY_INFORMATION
                    | PROTECTED_DACL_SECURITY_INFORMATION
                    | LABEL_SECURITY_INFORMATION,
                descriptor.0,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn prepare(&self) -> io::Result<Launch> {
        let mut raw = ptr::null_mut();
        let text = wide(self.sid.as_ref())?;
        // SAFETY: text is NUL-terminated and raw is a writable SID slot.
        if unsafe { ConvertStringSidToSidW(text.as_ptr(), &mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let sid = Local(raw);
        let capabilities = if self.less_privileged {
            vec![
                capability("registryRead")?,
                capability("lpacInstrumentation")?,
                capability("lpacCom")?,
            ]
        } else {
            vec![]
        };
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
                Capabilities: if entries.is_empty() {
                    ptr::null_mut()
                } else {
                    entries.as_mut_ptr()
                },
                CapabilityCount: entries.len() as u32,
                Reserved: 0,
            },
            policy: self
                .less_privileged
                .then_some(PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT),
            sid,
            package: self.sid.clone(),
            capabilities,
            _entries: entries,
        })
    }
}

/// All referenced storage lives from attribute setup through CreateProcessW.
pub(super) struct Launch {
    descriptor: SECURITY_CAPABILITIES,
    policy: Option<u32>,
    sid: Local,
    package: String,
    capabilities: Vec<Local>,
    _entries: Vec<SID_AND_ATTRIBUTES>,
}

/// Test the policy that matters on the actual token. Windows can reject
/// a user-mode TokenIsLessPrivilegedAppContainer query with error 87.
/// A package grant must work, and a grant to All Application Packages
/// alone must be ineffective for the opted-out token. No ACL is installed.
fn verify_access(token: &OwnedHandle, package: &str, opted_out: bool) -> io::Result<()> {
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
    for (group, allowed) in [(package, true), ("AC", !opted_out)] {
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
        retire: Option<Registration>,
    ) -> io::Result<()> {
        let checked = self.verify(process, job).and_then(|()| {
            if let Some(mut profile) = retire {
                profile.close()?;
            }
            // SAFETY: creation returned the suspended primary thread and we
            // still own the handle. Require exactly one outstanding suspend.
            if unsafe { ResumeThread(thread.as_raw_handle()) } == 1 {
                Ok(())
            } else {
                Err(invalid("cannot resume isolated process"))
            }
        });
        if checked.is_err() {
            // SAFETY: this is the retained process from our own launch. No
            // user source has been delivered. Dropping the Job also kills it.
            unsafe { TerminateProcess(process.as_raw_handle(), 1) };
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
        verify_access(&token, &self.package, self.policy.is_some())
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

    pub(super) fn count(&self) -> u32 {
        1 + u32::from(self.policy.is_some())
    }

    pub(super) fn bind(&self, attributes: &Attributes) -> io::Result<()> {
        if let Some(policy) = &self.policy {
            attributes.add(
                PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
                ptr::from_ref(policy).cast(),
                size_of::<u32>(),
            )?;
        }
        attributes.add(
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            ptr::from_ref(&self.descriptor).cast(),
            size_of::<SECURITY_CAPABILITIES>(),
        )
    }
}
