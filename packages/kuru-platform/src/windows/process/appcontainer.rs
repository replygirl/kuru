//! Test-only token and directory grants. The package identity is fresh for
//! every launch. It has no installed profile and therefore no saved files.
use super::{Attributes, invalid, wide};
use crate::windows::security::current_user_sid;
use std::{ffi::c_void, io, mem::size_of, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{
        Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
            SDDL_REVISION_1,
        },
        DACL_SECURITY_INFORMATION, DeriveCapabilitySidsFromName, LABEL_SECURITY_INFORMATION,
        PROTECTED_DACL_SECURITY_INFORMATION, SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES,
        SetFileSecurityW,
    },
    System::{
        SystemServices::SE_GROUP_ENABLED,
        Threading::{
            PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
        },
        WindowsProgramming::PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT,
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
        if !path.iter().any(|name| name.eq_ignore_ascii_case(&label)) {
            return Err(invalid("unexpected test profile storage location"));
        }
        Ok((
            registration,
            Identity {
                sid: sid?,
                less_privileged,
            },
            path,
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

#[derive(Clone)]
pub(super) struct Identity {
    sid: String,
    less_privileged: bool,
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
        }
    }

    /// Grant only on controlled objects created by the test. No ACL
    /// inheritance changes reach the existing project or home directory.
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
            vec![capability("registryRead")?, capability("lpacCom")?]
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
            _sid: sid,
            _capabilities: capabilities,
            _entries: entries,
        })
    }
}

/// All referenced storage lives from attribute setup through CreateProcessW.
pub(super) struct Launch {
    descriptor: SECURITY_CAPABILITIES,
    policy: Option<u32>,
    _sid: Local,
    _capabilities: Vec<Local>,
    _entries: Vec<SID_AND_ATTRIBUTES>,
}

impl Launch {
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
