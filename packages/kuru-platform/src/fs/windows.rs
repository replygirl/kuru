//! Audited Win32 filesystem interop. All public filesystem entrypoints are safe.
#![allow(unsafe_code)]

use super::*;
use crate::windows::security::{self, PrivateSecurity};
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Prefix;
use std::ptr::{null, null_mut};
use windows_sys::Wdk::Storage::FileSystem::{FileRenameInformationEx, NtSetInformationFile};
use windows_sys::Win32::Foundation::{
    ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE,
    RtlNtStatusToDosError, STATUS_PENDING, WAIT_OBJECT_0,
};
use windows_sys::Win32::Globalization::{
    CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, DELETE, FILE_ADD_FILE, FILE_ALL_ACCESS,
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
    FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO, FILE_TRAVERSE,
    FileAttributeTagInfo, FileDispositionInfo, FileIdInfo, FileStandardInfo,
    GetFileInformationByHandleEx, GetVolumeInformationByHandleW, MOVEFILE_WRITE_THROUGH,
    MoveFileExW, OPEN_ALWAYS, OPEN_EXISTING, READ_CONTROL, ReOpenFile, SYNCHRONIZE,
    SetFileInformationByHandle, WRITE_DAC,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;
use windows_sys::Win32::System::SystemServices::FILE_PERSISTENT_ACLS;
use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
use windows_sys::Win32::System::WindowsProgramming::{
    FILE_RENAME_FLAG_POSIX_SEMANTICS, FILE_RENAME_FLAG_REPLACE_IF_EXISTS,
};

pub(super) fn normalize(path: &Path) -> io::Result<PathBuf> {
    match path.components().next() {
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)) => {
            // Ordinary Win32 paths accept either separator. Our internal \\?\
            // prefix disables that conversion, so perform only this lossless
            // UTF-16 substitution before entering the extended-path API.
            let value: Vec<_> = path
                .as_os_str()
                .encode_wide()
                .map(|unit| {
                    if unit == u16::from(b'/') {
                        u16::from(b'\\')
                    } else {
                        unit
                    }
                })
                .collect();
            Ok(std::ffi::OsString::from_wide(&value).into())
        }
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_)) => {
            if path
                .as_os_str()
                .encode_wide()
                .any(|unit| unit == u16::from(b'/'))
            {
                return Err(invalid(
                    "forward slash in explicit verbatim filesystem path",
                ));
            }
            Ok(path.to_path_buf())
        }
        _ => Err(invalid(
            "checked filesystem requires an absolute local Windows volume path",
        )),
    }
}

pub(super) fn same_component(left: &OsStr, right: &OsStr) -> io::Result<bool> {
    let left: Vec<_> = left.encode_wide().collect();
    let right: Vec<_> = right.encode_wide().collect();
    let length = |units: &[u16]| {
        i32::try_from(units.len()).map_err(|_| invalid("Windows path component too long"))
    };
    // SAFETY: both UTF-16 buffers remain live for their exact lengths.
    match unsafe {
        CompareStringOrdinal(
            left.as_ptr(),
            length(&left)?,
            right.as_ptr(),
            length(&right)?,
            1,
        )
    } {
        CSTR_EQUAL => Ok(true),
        CSTR_LESS_THAN | CSTR_GREATER_THAN => Ok(false),
        _ => Err(io::Error::last_os_error()),
    }
}

fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let path = normalize(path)?;
    let mut value: Vec<_> = path.as_os_str().encode_wide().collect();
    if value.contains(&0) {
        return Err(invalid("NUL in native filesystem path"));
    }
    if !matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_)))
    {
        let mut extended: Vec<_> = "\\\\?\\".encode_utf16().collect();
        extended.extend(value);
        value = extended;
    }
    value.push(0);
    Ok(value)
}

/// `T` must be the exact native record for `kind`, accepting every returned bit
/// pattern; no reference-bearing or otherwise constrained Rust type is valid.
unsafe fn query<T: Default>(file: &File, kind: i32) -> io::Result<T> {
    let mut value = T::default();
    // SAFETY: callers pair each information class with its exact native output
    // structure; the file handle and properly aligned output remain live.
    let status = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            kind,
            (&mut value as *mut T).cast(),
            size_of::<T>() as u32,
        )
    };
    if status == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(value)
    }
}

fn check_standard(standard: &FILE_STANDARD_INFO, retained: bool) -> io::Result<()> {
    const MESSAGE: &str = "filesystem object is pending deletion or has an invalid size";
    let pending = standard.DeletePending != 0;
    if standard.EndOfFile < 0 || (pending && standard.NumberOfLinks != 0) {
        return Err(denied(MESSAGE));
    }
    if pending && !retained {
        if standard.Directory != 0 {
            return Err(denied(MESSAGE));
        }
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            UnlinkedFile(MESSAGE),
        ));
    }
    Ok(())
}

fn inspect_info(file: &File, allow_retained_delete_pending: bool) -> io::Result<ObjectInfo> {
    // SAFETY: each class below is paired with its exact plain native record.
    let attributes: FILE_ATTRIBUTE_TAG_INFO = unsafe { query(file, FileAttributeTagInfo)? };
    if attributes.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(denied("reparse points are not accepted filesystem objects"));
    }
    // SAFETY: FILE_STANDARD_INFO is the documented output for FileStandardInfo.
    let standard: FILE_STANDARD_INFO = unsafe { query(file, FileStandardInfo)? };
    check_standard(&standard, allow_retained_delete_pending)?;
    // SAFETY: FILE_ID_INFO retains the complete documented 128-bit identity.
    let identity: FILE_ID_INFO = unsafe { query(file, FileIdInfo)? };
    Ok(ObjectInfo {
        file: FileInfo {
            identity: FileIdentity {
                volume: identity.VolumeSerialNumber,
                object: identity.FileId.Identifier,
            },
            links: u64::from(standard.NumberOfLinks),
            len: standard.EndOfFile as u64,
        },
        directory: standard.Directory != 0,
    })
}

pub(super) fn info(file: &File) -> io::Result<ObjectInfo> {
    inspect_info(file, false)
}

pub(super) fn retained_info(file: &File) -> io::Result<ObjectInfo> {
    // POSIX replacement marks the old object for deletion while its already
    // held, now-unlinked handle remains readable. Ordinary admission still
    // uses strict info, and a delete-pending object with a live link is refused.
    inspect_info(file, true)
}

fn persistent_acls(file: &File) -> io::Result<()> {
    let mut flags = 0;
    // SAFETY: the held handle identifies the volume; only the writable flags
    // output is requested, so optional buffers are null with zero lengths.
    let status = unsafe {
        GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        )
    };
    if status == 0 {
        return Err(io::Error::last_os_error());
    }
    if flags & FILE_PERSISTENT_ACLS == 0 {
        return Err(denied(
            "private storage requires a filesystem enforcing persistent ACLs",
        ));
    }
    Ok(())
}

pub(super) fn require_private(file: &File) -> io::Result<()> {
    persistent_acls(file)?;
    security::require_private(file.as_handle(), false)
}

pub(super) fn private_chain(files: &[&File]) -> io::Result<()> {
    persistent_acls(
        files
            .last()
            .ok_or_else(|| invalid("missing private root"))?,
    )?;
    for file in files.iter().rev() {
        if security::private_status(file.as_handle())? {
            return Ok(());
        }
    }
    Err(denied(
        "owner-only descendants require a protected private ancestor",
    ))
}

fn open(
    path: &Path,
    access: u32,
    creation: u32,
    flags: u32,
    retention: NameRetention,
    security: Option<&PrivateSecurity>,
) -> io::Result<File> {
    let path = wide(path)?;
    let attributes = security.map(PrivateSecurity::attributes);
    let mut share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    if retention == NameRetention::Movable {
        share |= FILE_SHARE_DELETE;
    }
    // SAFETY: path is NUL-terminated UTF-16; optional attributes borrow a live
    // descriptor through this call. Inheritance is explicitly disabled. A
    // successful returned HANDLE receives exactly one RAII owner below.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            access,
            share,
            attributes
                .as_ref()
                .map_or(null(), |value| value as *const _),
            creation,
            flags | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateFileW success transfers unique handle ownership.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    Ok(File::from(handle))
}

pub(super) fn open_directory(
    _: Option<&File>,
    path: &Path,
    retention: NameRetention,
) -> io::Result<File> {
    // A metadata-only directory handle does not enforce the omitted DELETE
    // share on Windows. Traversal access is the narrowest tested right that
    // keeps a pinned directory name stable against DELETE opens and renames.
    let access = FILE_READ_ATTRIBUTES
        | READ_CONTROL
        | if retention == NameRetention::Pinned {
            FILE_TRAVERSE
        } else {
            0
        };
    open(
        path,
        access,
        OPEN_EXISTING,
        FILE_FLAG_BACKUP_SEMANTICS,
        retention,
        None,
    )
}

pub(super) fn create_directory(parent: &File, path: &Path) -> io::Result<()> {
    persistent_acls(parent)?;
    let security = PrivateSecurity::new(FILE_ALL_ACCESS, true)?;
    let attributes = security.attributes();
    let path = wide(path)?;
    // SAFETY: path/descriptor/attributes remain live, attributes deny handle
    // inheritance and install the protected ACL atomically with creation.
    if unsafe { CreateDirectoryW(path.as_ptr(), &attributes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn open_file(
    _: &File,
    path: &Path,
    mode: OpenMode,
    privacy: Privacy,
    retention: NameRetention,
) -> io::Result<File> {
    let (mut access, creation) = match mode {
        OpenMode::Read => (GENERIC_READ | READ_CONTROL, OPEN_EXISTING),
        OpenMode::ReadWrite => (GENERIC_READ | GENERIC_WRITE | READ_CONTROL, OPEN_EXISTING),
        OpenMode::New => (GENERIC_READ | GENERIC_WRITE | READ_CONTROL, CREATE_NEW),
        OpenMode::Lock => (GENERIC_READ | GENERIC_WRITE | READ_CONTROL, OPEN_ALWAYS),
    };
    if privacy == Privacy::OwnerOnly && !matches!(mode, OpenMode::Read) {
        access |= WRITE_DAC;
    }
    let security =
        if privacy == Privacy::OwnerOnly && matches!(mode, OpenMode::New | OpenMode::Lock) {
            Some(PrivateSecurity::new(FILE_ALL_ACCESS, false)?)
        } else {
            None
        };
    open(
        path,
        access,
        creation,
        FILE_ATTRIBUTE_NORMAL,
        retention,
        security.as_ref(),
    )
}

pub(super) fn seal_private(file: &File, executable: bool) -> io::Result<()> {
    let access = FILE_GENERIC_READ | if executable { FILE_GENERIC_EXECUTE } else { 0 };
    security::set_private(file.as_handle(), access)
}

pub(super) fn make_executable(_: &File) -> io::Result<()> {
    // Windows has no Unix executable mode; preserve the installed file's ACL.
    // Type/hash/version checks are separate from its extension and access policy.
    Ok(())
}

pub(super) fn copy_file_access(source: &File, staged: &File) -> io::Result<()> {
    // The original read handle includes READ_CONTROL; owner-private newly
    // created stages retain WRITE_DAC. Keep the source ACL's protected bit.
    staged.set_permissions(source.metadata()?.permissions())?;
    security::copy_file_dacl(source.as_handle(), staged.as_handle())
}

pub(super) fn prepare_file_replacement(staged: &File) -> io::Result<Option<File>> {
    // Capture DELETE while this exact staged object still carries its private
    // creation DACL. A later copied ordinary DACL may omit file DELETE while
    // the destination parent still authorizes replacement through DELETE_CHILD.
    reopen_for_rename(staged).map(Some)
}

/// A native handle denied the requested sharing mode. This says nothing
/// about whether an attempted filesystem mutation took effect.
pub fn is_sharing_violation(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32)
}

pub(super) fn reopen_for_rename(file: &File) -> io::Result<File> {
    // SAFETY: ReOpenFile derives a new handle from the retained exact object.
    let replacement = unsafe {
        ReOpenFile(
            file.as_raw_handle(),
            DELETE | SYNCHRONIZE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_FLAG_OPEN_REPARSE_POINT,
        )
    };
    if replacement == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful ReOpenFile transfers one unique handle owner.
    let replacement = unsafe { OwnedHandle::from_raw_handle(replacement) };
    Ok(File::from(replacement))
}

pub(super) fn file_access_token(source: &File) -> io::Result<Vec<u8>> {
    security::file_access_token(source.as_handle())
}

pub(super) fn retired_access_matches(
    source: &File,
    before: &[u8],
    after: &[u8],
) -> io::Result<bool> {
    // This exception cannot be used for a named or still-linked source. The
    // caller has already checked this held file's full identity and metadata;
    // the kernel's delete-pending bit proves it is the displaced old object.
    // SAFETY: FileStandardInfo returns the plain FILE_STANDARD_INFO record.
    let standard: FILE_STANDARD_INFO = unsafe { query(source, FileStandardInfo)? };
    Ok(standard.DeletePending != 0
        && standard.NumberOfLinks == 0
        && security::same_retired_file_access(before, after))
}

pub(super) fn finalize_file_access(source: &File, published: &File) -> io::Result<()> {
    security::restore_file_dacl_inheritance(source.as_handle(), published.as_handle())
}

pub(super) fn remove(
    _: &File,
    path: &Path,
    held: File,
) -> Result<(), (PublicationPhase, io::Error)> {
    let deletion = (|| -> io::Result<File> {
        let deletion = open(
            path,
            DELETE | READ_CONTROL | FILE_READ_ATTRIBUTES,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            NameRetention::Movable,
            None,
        )?;
        if checked_file(&deletion)?.identity != checked_file(&held)?.identity {
            return Err(denied("removal name no longer identifies the held object"));
        }
        Ok(deletion)
    })()
    .map_err(|error| (PublicationPhase::Rejected, error))?;
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: this DELETE-capable handle was checked against the retained full
    // file identity. The class matches this exact live native structure. Use
    // ordinary image-section checks, never POSIX unlink or ignored READONLY.
    let status = unsafe {
        SetFileInformationByHandle(
            deletion.as_raw_handle(),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if status == 0 {
        return Err((PublicationPhase::Uncertain, io::Error::last_os_error()));
    }
    // Neither our deletion handle nor the caller's old read handle may retain
    // a delete-pending object when the shared API checks actual disappearance.
    drop(deletion);
    drop(held);
    Ok(())
}

const MAX_TREE_DEPTH: usize = 128;

pub(super) fn remove_tree(
    _: &File,
    ancestors: &[(&Path, FileIdentity)],
    path: &Path,
    _: &std::ffi::OsStr,
    held: File,
    expected: FileIdentity,
    at: &mut PathBuf,
) -> Result<(), (PublicationPhase, io::Error)> {
    let mut removed = false;
    let _ancestors = pin_ancestors(ancestors, &mut removed)?;
    // A root that is already absent is the outcome this removal wants, not a
    // rejection: an earlier attempt, or the holder of a pending delete, got
    // there first. The absence check below still proves the outcome.
    match pin_directory(path, expected, &mut removed) {
        Ok(root_pin) => {
            remove_children(path, root_pin, &mut removed, 0, at)?;
            remove_empty_directory(path, held, expected).map_err(|(failure, error)| {
                (
                    if removed {
                        PublicationPhase::Uncertain
                    } else {
                        failure
                    },
                    error,
                )
            })?;
        }
        Err((_, error)) if error.kind() == io::ErrorKind::NotFound => drop(held),
        Err(failure) => return Err(failure),
    }
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err((PublicationPhase::Uncertain, error)),
        Ok(_) => {
            return Err((
                PublicationPhase::Uncertain,
                denied("removed directory name is still occupied"),
            ));
        }
    }
    Ok(())
}

fn phase(removed: bool) -> PublicationPhase {
    if removed {
        PublicationPhase::Uncertain
    } else {
        PublicationPhase::Rejected
    }
}

fn pin_ancestors(
    ancestors: &[(&Path, FileIdentity)],
    removed: &mut bool,
) -> Result<Vec<File>, (PublicationPhase, io::Error)> {
    ancestors
        .iter()
        .map(|(path, expected)| pin_directory(path, *expected, removed))
        .collect()
}

fn pin_directory(
    path: &Path,
    expected: FileIdentity,
    removed: &mut bool,
) -> Result<File, (PublicationPhase, io::Error)> {
    let current = open_directory(None, path, NameRetention::Pinned)
        .map_err(|error| (phase(*removed), error))?;
    let actual = info(&current).map_err(|error| (phase(*removed), error))?;
    if !actual.directory || actual.file.identity != expected {
        return Err((
            phase(*removed),
            denied("directory entry no longer identifies the held object"),
        ));
    }
    Ok(current)
}

/// Map an already-absent target to a completed step; every other failure keeps
/// its phase and error.
fn absent_is_done<T>(
    result: io::Result<T>,
    removed: bool,
) -> Result<Option<T>, (PublicationPhase, io::Error)> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err((phase(removed), error)),
    }
}

fn remove_children(
    directory: &Path,
    pin: File,
    removed: &mut bool,
    depth: usize,
    at: &mut PathBuf,
) -> Result<(), (PublicationPhase, io::Error)> {
    if depth >= MAX_TREE_DEPTH {
        return Err((
            phase(*removed),
            invalid("checked tree removal depth exceeded"),
        ));
    }
    // `at` names this directory while it is enumerated and each entry while it
    // is removed, so a failure leaves it at what refused; success restores it.
    let base = at.clone();
    for entry in std::fs::read_dir(directory).map_err(|error| (phase(*removed), error))? {
        at.clone_from(&base);
        let entry = entry.map_err(|error| (phase(*removed), error))?;
        let name = entry.file_name();
        *at = base.join(&name);
        component(&name).map_err(|error| (phase(*removed), error))?;
        let path = entry.path();
        #[cfg(test)]
        super::enumeration_seam::observe();
        // An enumerated name already gone by the time this removal opens it -
        // a delete-pending entry whose last handle closed after the
        // enumeration - is the outcome this loop wants, not a rejection.
        // `removed` stays untouched: we performed no removal here, and the
        // final absence check still proves the tree's disappearance.
        let Some(child_pin) = absent_is_done(
            open(
                &path,
                FILE_READ_ATTRIBUTES | READ_CONTROL,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                NameRetention::Pinned,
                None,
            ),
            *removed,
        )?
        else {
            continue;
        };
        let Some(child_info) = absent_is_done(info(&child_pin), *removed)? else {
            continue;
        };
        let Some(held) = absent_is_done(
            open(
                &path,
                FILE_READ_ATTRIBUTES | READ_CONTROL,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                NameRetention::Movable,
                None,
            ),
            *removed,
        )?
        else {
            continue;
        };
        let Some(held_info) = absent_is_done(info(&held), *removed)? else {
            continue;
        };
        if held_info.file.identity != child_info.file.identity
            || held_info.directory != child_info.directory
        {
            return Err((
                phase(*removed),
                denied("directory entry changed while opening checked removal handle"),
            ));
        }
        if child_info.directory {
            // The first inspection handle can also admit a regular file. Once
            // its type is known, acquire the stronger directory pin and bind
            // it to that same full identity before walking by pathname.
            let directory_pin = pin_directory(&path, child_info.file.identity, removed)?;
            drop(child_pin);
            remove_children(&path, directory_pin, removed, depth + 1, at)?;
            remove_empty_directory(&path, held, child_info.file.identity).map_err(
                |(failure, error)| {
                    (
                        if *removed {
                            PublicationPhase::Uncertain
                        } else {
                            failure
                        },
                        error,
                    )
                },
            )?;
        } else {
            drop(child_pin);
            remove_regular(&path, held, child_info.file.identity).map_err(|(failure, error)| {
                (
                    if *removed {
                        PublicationPhase::Uncertain
                    } else {
                        failure
                    },
                    error,
                )
            })?;
        }
        *removed = true;
    }
    drop(pin);
    *at = base;
    Ok(())
}

fn remove_empty_directory(
    path: &Path,
    held: File,
    expected: FileIdentity,
) -> Result<(), (PublicationPhase, io::Error)> {
    let held_info = info(&held).map_err(|error| (PublicationPhase::Rejected, error))?;
    if !held_info.directory || held_info.file.identity != expected {
        return Err((
            PublicationPhase::Rejected,
            denied("retained directory no longer has the expected identity"),
        ));
    }
    // A directory name that is already absent needs no deletion; that is this
    // removal's outcome, not a rejection.
    let deletion = match open(
        path,
        DELETE | READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_FLAG_BACKUP_SEMANTICS,
        NameRetention::Movable,
        None,
    ) {
        Ok(deletion) => deletion,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err((PublicationPhase::Rejected, error)),
    };
    let actual = info(&deletion).map_err(|error| (PublicationPhase::Rejected, error))?;
    if !actual.directory || actual.file.identity != held_info.file.identity {
        return Err((
            PublicationPhase::Rejected,
            denied("directory name no longer identifies the held object"),
        ));
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: the DELETE-capable handle was opened for this checked directory
    // and compared to the retained full identity before deletion is requested.
    let status = unsafe {
        SetFileInformationByHandle(
            deletion.as_raw_handle(),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if status == 0 {
        return Err((PublicationPhase::Uncertain, io::Error::last_os_error()));
    }
    drop(deletion);
    drop(held);
    Ok(())
}

fn remove_regular(
    path: &Path,
    held: File,
    expected: FileIdentity,
) -> Result<(), (PublicationPhase, io::Error)> {
    let held_info = info(&held).map_err(|error| (PublicationPhase::Rejected, error))?;
    if held_info.directory || held_info.file.identity != expected {
        return Err((
            PublicationPhase::Rejected,
            denied("retained file no longer has the expected identity"),
        ));
    }
    let deletion = open(
        path,
        DELETE | READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL,
        NameRetention::Movable,
        None,
    )
    .map_err(|error| (PublicationPhase::Rejected, error))?;
    let actual = info(&deletion).map_err(|error| (PublicationPhase::Rejected, error))?;
    if actual.directory || actual.file.identity != held_info.file.identity {
        return Err((
            PublicationPhase::Rejected,
            denied("file name no longer identifies the held object"),
        ));
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: the DELETE-capable checked regular-file handle remains live for
    // this synchronous disposition request.
    let status = unsafe {
        SetFileInformationByHandle(
            deletion.as_raw_handle(),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if status == 0 {
        return Err((PublicationPhase::Uncertain, io::Error::last_os_error()));
    }
    drop(deletion);
    drop(held);
    Ok(())
}

pub(super) fn publish(
    _: &File,
    source: &Path,
    source_file: &File,
    prepared_replacement: Option<&File>,
    destination_parent: &File,
    destination: &Path,
    policy: Publication,
) -> Result<(), (PublicationPhase, io::Error)> {
    if policy == Publication::ReplaceRegular {
        return replace_open_destination(
            destination_parent,
            source_file,
            prepared_replacement,
            destination,
        );
    }
    let source = wide(source).map_err(|error| (PublicationPhase::Rejected, error))?;
    let destination = wide(destination).map_err(|error| (PublicationPhase::Rejected, error))?;
    let flags = MOVEFILE_WRITE_THROUGH;
    // SAFETY: both paths are live, validated local names. Same-volume checks
    // happened before this call; COPY_ALLOWED is deliberately absent. Native
    // write-through publication replaces Unix parent-directory fsync here.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), flags) } == 0 {
        // Conservatively retain uncertainty once Windows attempted publication;
        // callers inspect held identity/receipts and never infer a rollback.
        Err((PublicationPhase::Uncertain, io::Error::last_os_error()))
    } else {
        Ok(())
    }
}

fn replace_open_destination(
    destination_parent: &File,
    source: &File,
    prepared_replacement: Option<&File>,
    destination: &Path,
) -> Result<(), (PublicationPhase, io::Error)> {
    let expected_parent =
        info(destination_parent).map_err(|error| (PublicationPhase::Rejected, error))?;
    if !expected_parent.directory {
        return Err((
            PublicationPhase::Rejected,
            denied("publication parent is not a directory"),
        ));
    }
    // The checked inspection handle has read rights only. Acquire creation
    // authority through a fresh directory open, then bind that short-lived
    // handle to the still-retained exact parent before it can authorize any
    // rename. A path rebound or reparse point is rejected before mutation.
    let parent_path = destination.parent().ok_or_else(|| {
        (
            PublicationPhase::Rejected,
            invalid("missing publication parent path"),
        )
    })?;
    let publication_parent = open(
        parent_path,
        FILE_ADD_FILE | SYNCHRONIZE | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_FLAG_BACKUP_SEMANTICS,
        NameRetention::Movable,
        None,
    )
    .map_err(|error| (PublicationPhase::Rejected, error))?;
    let actual_parent =
        info(&publication_parent).map_err(|error| (PublicationPhase::Rejected, error))?;
    if !actual_parent.directory || actual_parent.file.identity != expected_parent.file.identity {
        return Err((
            PublicationPhase::Rejected,
            denied("publication parent no longer has the retained identity"),
        ));
    }
    let name = destination.file_name().ok_or_else(|| {
        (
            PublicationPhase::Rejected,
            invalid("missing publication filename"),
        )
    })?;
    let name: Vec<_> = name.encode_wide().collect();
    if name.is_empty() || name.contains(&0) {
        return Err((
            PublicationPhase::Rejected,
            invalid("invalid native publication filename"),
        ));
    }
    let name_bytes = name
        .len()
        .checked_mul(size_of::<u16>())
        .and_then(|bytes| u32::try_from(bytes).ok())
        .ok_or_else(|| {
            (
                PublicationPhase::Rejected,
                invalid("native publication filename exceeds bound"),
            )
        })?;
    // FileRenameInformationEx requires the full structure, including its trailing
    // FileName placeholder, plus the UTF-16 bytes named by FileNameLength.
    let record_bytes = size_of::<FILE_RENAME_INFO>()
        .checked_add(name_bytes as usize)
        .ok_or_else(|| {
            (
                PublicationPhase::Rejected,
                invalid("native publication record exceeds bound"),
            )
        })?;
    let record_len = u32::try_from(record_bytes).map_err(|_| {
        (
            PublicationPhase::Rejected,
            invalid("native publication record exceeds bound"),
        )
    })?;
    let mut record = vec![0usize; record_bytes.div_ceil(size_of::<usize>())];
    let record_ptr = record.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: the usize-backed buffer is aligned for FILE_RENAME_INFO and is
    // sized through the complete variable-length UTF-16 FileName field.
    unsafe {
        (*record_ptr).Anonymous.Flags =
            FILE_RENAME_FLAG_REPLACE_IF_EXISTS | FILE_RENAME_FLAG_POSIX_SEMANTICS;
        (*record_ptr).RootDirectory = publication_parent.as_raw_handle();
        (*record_ptr).FileNameLength = name_bytes;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            record
                .as_mut_ptr()
                .cast::<u8>()
                .add(std::mem::offset_of!(FILE_RENAME_INFO, FileName)) as *mut u16,
            name.len(),
        );
    }
    let reopened = prepared_replacement
        .is_none()
        .then(|| prepare_file_replacement(source))
        .transpose()
        .map_err(|error| (PublicationPhase::Rejected, error))?
        .flatten();
    let renamed = prepared_replacement.or(reopened.as_ref()).ok_or_else(|| {
        (
            PublicationPhase::Rejected,
            invalid("missing Windows replacement handle"),
        )
    })?;
    let mut io_status = IO_STATUS_BLOCK::default();
    io_status.Anonymous.Status = STATUS_PENDING;
    // SAFETY: the source, aligned record, status block and retained exact
    // destination-parent handle remain live until authoritative completion.
    // The same record and rights passed the isolated native Windows fixture;
    // SetFileInformationByHandle(FileRenameInfoEx) rejected that fixture.
    let mut status = unsafe {
        NtSetInformationFile(
            renamed.as_raw_handle(),
            &mut io_status,
            record.as_mut_ptr().cast(),
            record_len,
            FileRenameInformationEx,
        )
    };
    if status == STATUS_PENDING {
        // ReOpenFile omitted FILE_FLAG_OVERLAPPED and retained SYNCHRONIZE.
        // Pending is unexpected for that synchronous file object, but the
        // caller cannot reconcile from a snapshot while its rename may still
        // complete. Keep every kernel-referenced input alive and wait for the
        // final IO_STATUS_BLOCK, just as the synchronous open normally does.
        loop {
            let waited = unsafe { WaitForSingleObject(renamed.as_raw_handle(), INFINITE) };
            if waited == WAIT_OBJECT_0 {
                // SAFETY: a completed file-object wait publishes IO_STATUS_BLOCK.
                status = unsafe { io_status.Anonymous.Status };
                if status != STATUS_PENDING {
                    break;
                }
            }
            // A spurious signal or failed wait still cannot release borrowed
            // storage or permit a concurrent retry; avoid a busy loop.
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    if status == 0 {
        Ok(())
    } else {
        // Keep the NTSTATUS as well as its Win32 mapping for exact diagnosis.
        let mapped = unsafe { RtlNtStatusToDosError(status) };
        Err((
            PublicationPhase::Uncertain,
            io::Error::new(
                io::Error::from_raw_os_error(mapped as i32).kind(),
                format!("native replacement NTSTATUS {status:#010x} (Win32 {mapped})"),
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::{Read, Write};
    use windows_sys::Win32::Storage::FileSystem::FILE_LIST_DIRECTORY;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;

    #[test]
    fn native_boolean_flags_accept_any_nonzero_byte_as_true() {
        let mut info = FILE_STANDARD_INFO {
            DeletePending: 0xff,
            ..Default::default()
        };
        let error = check_standard(&info, false).unwrap_err();
        assert!(is_unlinked_file_denial(&error));
        assert!(check_standard(&info, true).is_ok());
        info.Directory = 0xff;
        let error = check_standard(&info, false).unwrap_err();
        assert!(!is_unlinked_file_denial(&error));
    }

    #[test]
    fn pending_deletion_alone_cannot_prove_file_displacement() {
        for (links, directory, size) in [(1, false, 1), (0, true, 1), (0, false, -1)] {
            let info = FILE_STANDARD_INFO {
                DeletePending: 1,
                NumberOfLinks: links,
                Directory: u8::from(directory),
                EndOfFile: size,
                ..Default::default()
            };
            let error = check_standard(&info, false).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
            assert!(!is_unlinked_file_denial(&error));
            if !directory {
                assert!(check_standard(&info, true).is_err());
            }
        }
    }

    #[test]
    fn pinned_directory_open_prevents_delete_and_rename_until_release() {
        let temporary = tempfile::tempdir().unwrap();
        let delete_path = temporary.path().join("held-delete");
        fs::create_dir(&delete_path).unwrap();
        fs::write(delete_path.join("item"), b"original").unwrap();
        let retained =
            Directory::open(&delete_path, Privacy::Inherited, NameRetention::Pinned).unwrap();
        let identity = retained.identity();
        let denied_delete = open(
            &delete_path,
            DELETE,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap_err();
        assert_eq!(denied_delete.raw_os_error(), Some(32));
        assert_eq!(retained.identity(), identity);
        assert_eq!(fs::read(delete_path.join("item")).unwrap(), b"original");
        drop(retained);
        let unpinned_delete = open(
            &delete_path,
            DELETE,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        assert_eq!(info(&unpinned_delete).unwrap().file.identity, identity);
        drop(unpinned_delete);

        let rename_path = temporary.path().join("held-rename");
        let moved_path = temporary.path().join("moved");
        fs::create_dir(&rename_path).unwrap();
        fs::write(rename_path.join("item"), b"original").unwrap();
        let retained =
            Directory::open(&rename_path, Privacy::Inherited, NameRetention::Pinned).unwrap();
        let identity = retained.identity();
        let denied_rename = fs::rename(&rename_path, &moved_path).unwrap_err();
        assert_eq!(denied_rename.raw_os_error(), Some(32));
        assert_eq!(retained.identity(), identity);
        assert_eq!(fs::read(rename_path.join("item")).unwrap(), b"original");
        assert!(!moved_path.exists());
        drop(retained);
        fs::rename(&rename_path, &moved_path).unwrap();
        let moved =
            Directory::open(&moved_path, Privacy::Inherited, NameRetention::Movable).unwrap();
        assert_eq!(moved.identity(), identity);
        assert_eq!(fs::read(moved_path.join("item")).unwrap(), b"original");
        assert!(!rename_path.exists());

        let movable_path = temporary.path().join("movable");
        let movable_moved = temporary.path().join("movable-moved");
        fs::create_dir(&movable_path).unwrap();
        fs::write(movable_path.join("item"), b"movable").unwrap();
        let movable =
            Directory::open(&movable_path, Privacy::Inherited, NameRetention::Movable).unwrap();
        let movable_identity = movable.identity();
        fs::rename(&movable_path, &movable_moved).unwrap();
        assert_eq!(movable.identity(), movable_identity);
        assert_eq!(fs::read(movable_moved.join("item")).unwrap(), b"movable");
    }

    #[test]
    fn checked_removal_directory_pin_prevents_rebind_until_release() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("held");
        let moved_path = temporary.path().join("moved");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("item"), b"original").unwrap();
        let expected = Directory::open(&path, Privacy::Inherited, NameRetention::Movable)
            .unwrap()
            .identity();
        let mut removed = false;
        let pin = pin_directory(&path, expected, &mut removed).unwrap();
        let denied = fs::rename(&path, &moved_path).unwrap_err();
        assert_eq!(denied.raw_os_error(), Some(32));
        assert_eq!(info(&pin).unwrap().file.identity, expected);
        assert_eq!(fs::read(path.join("item")).unwrap(), b"original");
        assert!(!moved_path.exists());
        assert!(!removed);
        drop(pin);
        fs::rename(&path, &moved_path).unwrap();
        let moved =
            Directory::open(&moved_path, Privacy::Inherited, NameRetention::Movable).unwrap();
        assert_eq!(moved.identity(), expected);
        assert_eq!(fs::read(moved_path.join("item")).unwrap(), b"original");
    }

    #[test]
    fn retained_directory_rights_distinguish_delete_open_from_path_rename() {
        let temporary = tempfile::tempdir().unwrap();
        let cases = [
            ("metadata", FILE_READ_ATTRIBUTES | READ_CONTROL),
            (
                "traverse",
                FILE_READ_ATTRIBUTES | READ_CONTROL | FILE_TRAVERSE,
            ),
            (
                "list",
                FILE_READ_ATTRIBUTES | READ_CONTROL | FILE_LIST_DIRECTORY,
            ),
        ];
        for (name, access) in cases {
            let delete_path = temporary.path().join(format!("{name}-delete"));
            fs::create_dir(&delete_path).unwrap();
            fs::write(delete_path.join("item"), b"original").unwrap();
            let retained = open(
                &delete_path,
                access,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                NameRetention::Pinned,
                None,
            );
            let retained = match retained {
                Ok(retained) => retained,
                Err(error) => {
                    assert_ne!(name, "metadata", "the production access must open: {error}");
                    writeln!(
                        io::stderr(),
                        "pinned_directory_rights case={name} open={:?}",
                        error.raw_os_error()
                    )
                    .unwrap();
                    continue;
                }
            };
            let identity = info(&retained).unwrap().file.identity;
            let delete_result = open(
                &delete_path,
                DELETE,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                NameRetention::Movable,
                None,
            );
            let delete_code = delete_result
                .as_ref()
                .err()
                .and_then(io::Error::raw_os_error);
            drop(delete_result);
            assert_eq!(info(&retained).unwrap().file.identity, identity);
            assert_eq!(fs::read(delete_path.join("item")).unwrap(), b"original");
            writeln!(
                io::stderr(),
                "pinned_directory_rights case={name} open=ok delete_open={delete_code:?} delete_identity=true delete_bytes=true"
            )
            .unwrap();
            drop(retained);
            let unpinned_delete = open(
                &delete_path,
                DELETE,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                NameRetention::Movable,
                None,
            )
            .expect("same-path DELETE open must succeed without the retained handle");
            drop(unpinned_delete);
            writeln!(
                io::stderr(),
                "pinned_directory_rights case={name} unpinned_delete=ok"
            )
            .unwrap();

            // Keep the rename independent of the DELETE-open attempt so one
            // probe cannot alter the sharing state observed by the other.
            let rename_path = temporary.path().join(format!("{name}-rename"));
            let moved_path = temporary.path().join(format!("{name}-moved"));
            fs::create_dir(&rename_path).unwrap();
            fs::write(rename_path.join("item"), b"original").unwrap();
            let retained = open(
                &rename_path,
                access,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                NameRetention::Pinned,
                None,
            )
            .unwrap();
            let identity = info(&retained).unwrap().file.identity;
            let rename_result = fs::rename(&rename_path, &moved_path);
            let rename_code = rename_result
                .as_ref()
                .err()
                .and_then(io::Error::raw_os_error);
            let renamed_with_retained_handle = rename_result.is_ok();
            writeln!(
                io::stderr(),
                "pinned_directory_rights case={name} rename={rename_code:?}"
            )
            .unwrap();
            match rename_result {
                Ok(()) => {
                    let moved =
                        Directory::open(&moved_path, Privacy::Inherited, NameRetention::Movable)
                            .unwrap();
                    assert_eq!(moved.identity(), identity);
                    assert_eq!(fs::read(moved_path.join("item")).unwrap(), b"original");
                    assert!(!rename_path.exists());
                    fs::create_dir(&rename_path).unwrap();
                    fs::write(rename_path.join("replacement"), b"replacement").unwrap();
                    let replacement =
                        Directory::open(&rename_path, Privacy::Inherited, NameRetention::Movable)
                            .unwrap();
                    assert_ne!(replacement.identity(), identity);
                    assert_eq!(
                        fs::read(rename_path.join("replacement")).unwrap(),
                        b"replacement"
                    );
                }
                Err(_) => {
                    let original =
                        Directory::open(&rename_path, Privacy::Inherited, NameRetention::Movable)
                            .unwrap();
                    assert_eq!(original.identity(), identity);
                    assert_eq!(fs::read(rename_path.join("item")).unwrap(), b"original");
                    assert!(!moved_path.exists());
                }
            }
            assert_eq!(info(&retained).unwrap().file.identity, identity);
            drop(retained);
            if !renamed_with_retained_handle {
                fs::rename(&rename_path, &moved_path)
                    .expect("same-path rename must succeed without the retained handle");
                let moved =
                    Directory::open(&moved_path, Privacy::Inherited, NameRetention::Movable)
                        .unwrap();
                assert_eq!(moved.identity(), identity);
                assert_eq!(fs::read(moved_path.join("item")).unwrap(), b"original");
            }
            writeln!(
                io::stderr(),
                "pinned_directory_rights case={name} rename_identity=true rename_bytes=true unpinned_rename={}",
                if renamed_with_retained_handle { "not_needed" } else { "ok" }
            )
            .unwrap();
        }
    }

    #[test]
    fn separator_conversion_preserves_raw_utf16_and_explicit_verbatim_policy() {
        let ordinary = [67, 58, 92, 0xd800, 47, 0xdc00, 92, 65];
        let path = PathBuf::from(std::ffi::OsString::from_wide(&ordinary));
        let normalized: Vec<_> = normalize(&path)
            .unwrap()
            .as_os_str()
            .encode_wide()
            .collect();
        assert_eq!(normalized, [67, 58, 92, 0xd800, 92, 0xdc00, 92, 65]);
        let mut extended: Vec<_> = "\\\\?\\".encode_utf16().collect();
        extended.extend(&normalized);
        let expected = PathBuf::from(std::ffi::OsString::from_wide(&extended));
        assert_eq!(normalize(&expected).unwrap(), expected);
        extended.push(0);
        assert_eq!(wide(&path).unwrap(), extended);
        let mut invalid: Vec<_> = "\\\\?\\".encode_utf16().collect();
        invalid.extend(ordinary);
        assert!(normalize(Path::new(&std::ffi::OsString::from_wide(&invalid))).is_err());
    }
    use windows_sys::Win32::System::SystemServices::IO_REPARSE_TAG_MOUNT_POINT;

    fn junction(path: &Path, destination: &Path) {
        std::fs::create_dir(path).unwrap();
        let file = open(
            path,
            GENERIC_WRITE | READ_CONTROL,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let native = wide(destination).unwrap();
        let print = native[4..native.len() - 1].to_vec();
        let substitute: Vec<_> = "\\??\\"
            .encode_utf16()
            .chain(print.iter().copied())
            .collect();
        let substitute_bytes = u16::try_from(substitute.len() * 2).unwrap();
        let print_bytes = u16::try_from(print.len() * 2).unwrap();
        let data_bytes = 8 + substitute_bytes + 2 + print_bytes + 2;
        let mut buffer = Vec::new();
        buffer.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
        buffer.extend_from_slice(&data_bytes.to_le_bytes());
        buffer.extend_from_slice(&0u16.to_le_bytes());
        buffer.extend_from_slice(&0u16.to_le_bytes());
        buffer.extend_from_slice(&substitute_bytes.to_le_bytes());
        buffer.extend_from_slice(&(substitute_bytes + 2).to_le_bytes());
        buffer.extend_from_slice(&print_bytes.to_le_bytes());
        for character in substitute
            .into_iter()
            .chain(Some(0))
            .chain(print)
            .chain(Some(0))
        {
            buffer.extend_from_slice(&character.to_le_bytes());
        }
        let mut returned = 0;
        // SAFETY: this isolated empty fixture directory is uniquely owned by the
        // test. The bounded mount-point buffer follows REPARSE_DATA_BUFFER's
        // documented byte layout, and synchronous DeviceIoControl retains no
        // pointers. No external path or live user directory is modified.
        assert_ne!(
            unsafe {
                DeviceIoControl(
                    file.as_raw_handle(),
                    FSCTL_SET_REPARSE_POINT,
                    buffer.as_ptr().cast(),
                    buffer.len() as u32,
                    null_mut(),
                    0,
                    &mut returned,
                    null_mut(),
                )
            },
            0,
            "create native junction fixture: {}",
            io::Error::last_os_error()
        );
    }

    #[test]
    fn real_junctions_are_rejected_at_the_leaf_and_in_ancestors() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let outside = Directory::ensure_private(&temporary.path().join("outside")).unwrap();
        outside
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"outside bytes")
            .unwrap();
        let alias = directory.path().join("junction");
        junction(&alias, outside.path());
        assert!(directory.read(OsStr::new("junction")).is_err());
        assert!(directory.lock_file(OsStr::new("junction")).is_err());
        assert!(Directory::open(&alias, Privacy::OwnerOnly, NameRetention::Movable).is_err());
        assert!(Directory::ensure_private(&alias.join("new-child")).is_err());
        assert!(!outside.path().join("new-child").exists());
        assert_eq!(
            std::fs::read(outside.path().join("sentinel")).unwrap(),
            b"outside bytes"
        );
        std::fs::remove_dir(&alias).unwrap();
        assert!(outside.path().join("sentinel").is_file());
    }

    #[test]
    fn checked_tree_removal_rejects_a_junction_without_touching_its_target() {
        let temporary = tempfile::tempdir().unwrap();
        let root_path = temporary.path().join("root");
        let root = Directory::ensure_private(&root_path).unwrap();
        let outside = Directory::ensure_private(&temporary.path().join("outside")).unwrap();
        outside
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"outside bytes")
            .unwrap();
        let alias = root_path.join("junction");
        junction(&alias, outside.path());

        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert!(alias.exists());
        assert_eq!(
            std::fs::read(outside.path().join("sentinel")).unwrap(),
            b"outside bytes"
        );

        std::fs::remove_dir(&alias).unwrap();
        Directory::open(&root_path, Privacy::OwnerOnly, NameRetention::Movable)
            .unwrap()
            .remove_tree()
            .unwrap();
    }

    #[test]
    fn checked_tree_removal_reports_uncertain_after_a_held_root_blocks_final_unlink() {
        let temporary = tempfile::tempdir().unwrap();
        let root_path = temporary.path().join("root");
        let root = Directory::ensure_private(&root_path).unwrap();
        root.create_new(OsStr::new("removed-first"))
            .unwrap()
            .write_all(b"removed before the final directory unlink")
            .unwrap();
        let pinned =
            Directory::open(&root_path, Privacy::OwnerOnly, NameRetention::Pinned).unwrap();

        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert!(root_path.exists());
        assert!(
            !root_path.join("removed-first").exists(),
            "a native final-unlink failure after child removal is uncertain, not retry-safe"
        );

        drop(pinned);
        match Directory::open(&root_path, Privacy::OwnerOnly, NameRetention::Movable) {
            Ok(root) => root.remove_tree().unwrap(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => panic!("held root had an unexpected cleanup result: {error}"),
        }
        assert_eq!(
            std::fs::symlink_metadata(&root_path).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }

    /// The mapping behind the cold-start cleanup failure: a delete-pending
    /// entry is still enumerated, and once its last handle closes the name is
    /// gone, so the removal's own opens see ERROR_FILE_NOT_FOUND. That is this
    /// removal's outcome, not a rejection.
    #[test]
    fn checked_tree_removal_completes_when_a_pending_delete_finishes_after_enumeration() {
        let temporary = tempfile::tempdir().unwrap();
        let root_path = temporary.path().join("root");
        let root = Directory::ensure_private(&root_path).unwrap();
        root.create_new(OsStr::new("pending"))
            .unwrap()
            .write_all(b"delete-pending bytes")
            .unwrap();
        root.create_new(OsStr::new("retained"))
            .unwrap()
            .write_all(b"ordinary bytes")
            .unwrap();
        let deletion = open(
            &root_path.join("pending"),
            DELETE | READ_CONTROL | FILE_READ_ATTRIBUTES,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        // SAFETY: this DELETE-capable handle on the test's own fixture file
        // stays live for the synchronous disposition request, which follows the
        // same class and layout as the checked removal above.
        let status = unsafe {
            SetFileInformationByHandle(
                deletion.as_raw_handle(),
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        };
        assert_ne!(status, 0, "the fixture must reach a delete-pending state");
        // Close the last handle in the window between enumeration and the
        // removal's own open, completing the pending delete right there.
        let mut deletion = Some(deletion);
        let _seam = crate::fs::enumeration_seam::install(move || {
            deletion.take();
        });

        root.remove_tree().unwrap();
        assert_eq!(
            std::fs::symlink_metadata(&root_path).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn checked_removal_rejects_rebound_names_without_touching_either_identity() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();

        let mut file = directory.create_new(OsStr::new("file")).unwrap();
        file.write_all(b"original file").unwrap();
        drop(file);
        let file_path = directory.path().join("file");
        let held_file = open(
            &file_path,
            FILE_READ_ATTRIBUTES | READ_CONTROL,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let file_identity = info(&held_file).unwrap().file.identity;
        let parked_file = directory.path().join("parked-file");
        fs::rename(&file_path, &parked_file).unwrap();
        directory
            .create_new(OsStr::new("file"))
            .unwrap()
            .write_all(b"replacement file")
            .unwrap();
        let error = remove_regular(&file_path, held_file, file_identity).unwrap_err();
        assert_eq!(error.0, PublicationPhase::Rejected);
        assert_eq!(fs::read(&parked_file).unwrap(), b"original file");
        assert_eq!(fs::read(&file_path).unwrap(), b"replacement file");

        let dir_path = directory.path().join("child");
        let child = Directory::ensure_private(&dir_path).unwrap();
        child
            .create_new(OsStr::new("original"))
            .unwrap()
            .write_all(b"original directory")
            .unwrap();
        drop(child);
        let held_dir = open(
            &dir_path,
            FILE_READ_ATTRIBUTES | READ_CONTROL,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let dir_identity = info(&held_dir).unwrap().file.identity;
        let parked_dir = directory.path().join("parked-child");
        fs::rename(&dir_path, &parked_dir).unwrap();
        let replacement = Directory::ensure_private(&dir_path).unwrap();
        replacement
            .create_new(OsStr::new("replacement"))
            .unwrap()
            .write_all(b"replacement directory")
            .unwrap();
        drop(replacement);
        let error = remove_empty_directory(&dir_path, held_dir, dir_identity).unwrap_err();
        assert_eq!(error.0, PublicationPhase::Rejected);
        assert_eq!(
            fs::read(parked_dir.join("original")).unwrap(),
            b"original directory"
        );
        assert_eq!(
            fs::read(dir_path.join("replacement")).unwrap(),
            b"replacement directory"
        );

        let mut removed = false;
        let error = pin_directory(&dir_path, dir_identity, &mut removed).unwrap_err();
        assert_eq!(error.0, PublicationPhase::Rejected);
        assert!(!removed);

        directory.remove_tree().unwrap();
    }

    #[test]
    fn checked_removal_marks_real_late_refusals_uncertain_and_preserves_contents() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut file = directory.create_new(OsStr::new("readonly")).unwrap();
        file.write_all(b"readonly bytes").unwrap();
        drop(file);
        let file_path = directory.path().join("readonly");
        let mut permissions = fs::metadata(&file_path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file_path, permissions).unwrap();
        let held_file = open(
            &file_path,
            FILE_READ_ATTRIBUTES | READ_CONTROL,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let file_identity = info(&held_file).unwrap().file.identity;
        let error = remove_regular(&file_path, held_file, file_identity).unwrap_err();
        assert_eq!(error.0, PublicationPhase::Uncertain);
        assert_eq!(fs::read(&file_path).unwrap(), b"readonly bytes");
        assert!(fs::metadata(&file_path).unwrap().permissions().readonly());

        let child_path = directory.path().join("nonempty");
        let child = Directory::ensure_private(&child_path).unwrap();
        drop(child);
        let held_dir = open(
            &child_path,
            FILE_READ_ATTRIBUTES | READ_CONTROL,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let child_identity = info(&held_dir).unwrap().file.identity;
        fs::write(child_path.join("retained"), b"child bytes").unwrap();
        let error = remove_empty_directory(&child_path, held_dir, child_identity).unwrap_err();
        assert_eq!(error.0, PublicationPhase::Uncertain);
        assert_eq!(
            fs::read(child_path.join("retained")).unwrap(),
            b"child bytes"
        );

        let mut permissions = fs::metadata(&file_path).unwrap().permissions();
        #[allow(
            clippy::permissions_set_readonly_false,
            reason = "Windows-only test clears the Windows READONLY attribute before cleanup"
        )]
        permissions.set_readonly(false);
        fs::set_permissions(&file_path, permissions).unwrap();
        directory.remove_tree().unwrap();
    }

    #[test]
    fn a_real_conflicting_handle_preserves_old_bytes_on_native_replace_failure() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        directory
            .create_new(OsStr::new("published"))
            .unwrap()
            .write_all(b"old")
            .unwrap();
        let mut candidate = directory.create_new(OsStr::new("candidate")).unwrap();
        candidate.write_all(b"new").unwrap();
        let pinned =
            Directory::open(directory.path(), Privacy::OwnerOnly, NameRetention::Pinned).unwrap();
        let held = pinned.read(OsStr::new("published")).unwrap();
        let error = directory
            .publish_file(
                &directory,
                OsStr::new("candidate"),
                &candidate,
                OsStr::new("published"),
                Publication::ReplaceRegular,
            )
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(std::fs::read(&error.destination).unwrap(), b"old");
        assert_eq!(
            std::fs::read(directory.path().join("candidate")).unwrap(),
            b"new"
        );
        drop(held);
        drop(pinned);
        directory
            .publish_file(
                &directory,
                OsStr::new("candidate"),
                &candidate,
                OsStr::new("published"),
                Publication::ReplaceRegular,
            )
            .unwrap_or_else(|error| panic!("native replacement failed: {error:?}"));
        assert_eq!(
            std::fs::read(directory.path().join("published")).unwrap(),
            b"new"
        );
    }

    struct AccessDiagnostic<'a> {
        protected: u8,
        owner: &'a [u8],
        revision: u8,
        aces: Vec<AceDiagnostic<'a>>,
    }

    struct AceDiagnostic<'a> {
        kind: u8,
        flags: u8,
        size: usize,
        mask_slot: Option<&'a [u8]>,
        payload: &'a [u8],
    }

    // Test-only parser for security::canonical_access_token's current framing.
    // Report component equality, never owner or ACE bytes.
    fn parse_access_token(token: &[u8]) -> AccessDiagnostic<'_> {
        let owner_len = u32::from_le_bytes(token[1..5].try_into().unwrap()) as usize;
        let owner_end = 5 + owner_len;
        let owner = &token[5..owner_end];
        let revision = token[owner_end];
        let ace_count = u32::from_le_bytes(token[owner_end + 1..owner_end + 5].try_into().unwrap());
        let ace_len =
            u32::from_le_bytes(token[owner_end + 5..owner_end + 9].try_into().unwrap()) as usize;
        let ace_bytes = &token[owner_end + 9..];
        assert_eq!(ace_bytes.len(), ace_len);
        let mut remaining = ace_bytes;
        let mut aces = Vec::new();
        for _ in 0..ace_count {
            let size = u16::from_le_bytes(remaining[2..4].try_into().unwrap()) as usize;
            assert!(size >= 4 && size <= remaining.len());
            let (ace, rest) = remaining.split_at(size);
            aces.push(AceDiagnostic {
                kind: ace[0],
                flags: ace[1],
                size,
                mask_slot: (size >= 8).then(|| &ace[4..8]),
                payload: if size >= 8 { &ace[8..] } else { &ace[4..] },
            });
            remaining = rest;
        }
        assert!(remaining.is_empty());
        AccessDiagnostic {
            protected: token[0],
            owner,
            revision,
            aces,
        }
    }

    fn access_token_difference(before: &[u8], after: &[u8]) -> String {
        let before = parse_access_token(before);
        let after = parse_access_token(after);
        let inherited = windows_sys::Win32::Security::INHERITED_ACE as u8;
        let mut inherited_cleared = 0;
        let mut inherited_added = 0;
        let mut other_flag_changes = 0;
        for (left, right) in before.aces.iter().zip(&after.aces) {
            if left.flags & inherited != 0 && right.flags & inherited == 0 {
                inherited_cleared += 1;
            } else if left.flags & inherited == 0 && right.flags & inherited != 0 {
                inherited_added += 1;
            }
            if (left.flags ^ right.flags) & !inherited != 0 {
                other_flag_changes += 1;
            }
        }
        let changed: Vec<_> = before
            .aces
            .iter()
            .zip(&after.aces)
            .enumerate()
            .filter_map(|(index, (left, right))| {
                let same = left.kind == right.kind
                    && left.flags == right.flags
                    && left.size == right.size
                    && left.mask_slot == right.mask_slot
                    && left.payload == right.payload;
                (!same).then(|| {
                    format!(
                        "{index}: type={}, flags={}/0x{:02x}->0x{:02x}/xor=0x{:02x}/inherited_provenance_only={}, size={}, mask_slot={}, payload={}",
                        left.kind == right.kind,
                        left.flags == right.flags,
                        left.flags,
                        right.flags,
                        left.flags ^ right.flags,
                        left.flags ^ right.flags == windows_sys::Win32::Security::INHERITED_ACE as u8,
                        left.size == right.size,
                        left.mask_slot == right.mask_slot,
                        left.payload == right.payload,
                    )
                })
            })
            .take(16)
            .collect();
        format!(
            "protected={}, owner={}, revision={}, ace_count={}/{}, inherited_cleared={}, inherited_added={}, other_flag_changes={}, changed_aces=[{}]",
            before.protected == after.protected,
            before.owner == after.owner,
            before.revision == after.revision,
            before.aces.len(),
            after.aces.len(),
            inherited_cleared,
            inherited_added,
            other_flag_changes,
            changed.join("; "),
        )
    }

    #[test]
    fn access_token_diagnostic_parser_uses_canonical_field_boundaries() {
        let token = [
            1, 2, 0, 0, 0, 0xaa, 0xbb, 2, 2, 0, 0, 0, 12, 0, 0, 0, 0, 0, 8, 0, 1, 2, 3, 4, 0x7f, 0,
            4, 0,
        ];
        let parts = parse_access_token(&token);
        assert_eq!(parts.protected, 1);
        assert_eq!(parts.owner, [0xaa, 0xbb]);
        assert_eq!(parts.revision, 2);
        assert_eq!(parts.aces.len(), 2);
        assert_eq!(parts.aces[0].size, 8);
        assert_eq!(parts.aces[0].mask_slot, Some(&[1, 2, 3, 4][..]));
        assert_eq!(parts.aces[1].mask_slot, None);
        assert!(parts.aces[1].payload.is_empty());
    }

    #[test]
    fn retained_old_access_is_verified_after_checked_posix_replacement() {
        let temporary = tempfile::tempdir().unwrap();
        let directory =
            Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable).unwrap();
        directory
            .create_new(OsStr::new("published"))
            .unwrap()
            .write_all(b"old")
            .unwrap();
        let mut old = directory.read(OsStr::new("published")).unwrap();
        let old_identity = info(&old).unwrap().file.identity;
        let stage = directory
            .create_private_directory(OsStr::new("stage"))
            .unwrap();
        let mut candidate = stage.create_new(OsStr::new("payload")).unwrap();
        candidate.write_all(b"new").unwrap();
        let access = crate::fs::copy_file_access(&old, &candidate).unwrap();
        crate::fs::verify_file_access(&old, &access).unwrap();
        let before_publish = file_access_token(&old).unwrap();
        assert!(
            before_publish == file_access_token(&old).unwrap(),
            "source access token changed before publication"
        );
        assert!(
            !retired_access_matches(&old, &before_publish, &before_publish).unwrap(),
            "a still-linked source was treated as a retired file"
        );
        let source =
            Directory::open(stage.path(), Privacy::Inherited, NameRetention::Movable).unwrap();
        assert_eq!(source.identity(), stage.identity());
        directory
            .publish_file_with_access(
                &source,
                OsStr::new("payload"),
                &candidate,
                &access,
                OsStr::new("published"),
                Publication::ReplaceRegular,
            )
            .unwrap();
        let after_publish = file_access_token(&old).unwrap();
        assert!(
            security::same_retired_file_access(&before_publish, &after_publish),
            "retired source changed more than inherited-ACE provenance: {}",
            access_token_difference(&before_publish, &after_publish)
        );
        assert!(
            retired_access_matches(&old, &before_publish, &after_publish).unwrap(),
            "retained old file did not satisfy the checked zero-link retirement boundary"
        );
        crate::fs::finalize_file_access(&old, &candidate).unwrap();
        let after_finalize = file_access_token(&old).unwrap();
        writeln!(
            std::io::stderr().lock(),
            "retained-old access after publish: {}; after finalize: {}",
            access_token_difference(&before_publish, &after_publish),
            access_token_difference(&before_publish, &after_finalize),
        )
        .unwrap();
        crate::fs::verify_retained_file_access(&old, &access).unwrap();
        assert_eq!(crate::fs::retained_file_info(&old).unwrap().links, 0);
        assert_eq!(
            info(&old)
                .err()
                .expect("retired object was accepted")
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        let mut old_bytes = Vec::new();
        old.read_to_end(&mut old_bytes).unwrap();
        assert_eq!(old_bytes, b"old");
        assert_eq!(
            crate::fs::retained_file_info(&old).unwrap().identity,
            old_identity
        );
        assert_eq!(
            std::fs::read(directory.path().join("published")).unwrap(),
            b"new"
        );
    }

    #[test]
    fn retained_access_refuses_a_new_hardlink_before_publication() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        directory
            .create_new(OsStr::new("source"))
            .unwrap()
            .write_all(b"source bytes")
            .unwrap();
        let source = directory.read(OsStr::new("source")).unwrap();
        let stage = directory
            .create_private_directory(OsStr::new("stage"))
            .unwrap();
        let candidate = stage.create_new(OsStr::new("payload")).unwrap();
        let access = crate::fs::copy_file_access(&source, &candidate).unwrap();
        crate::fs::verify_retained_file_access(&source, &access).unwrap();
        let unrelated = directory.create_new(OsStr::new("unrelated")).unwrap();
        assert_eq!(
            crate::fs::verify_retained_file_access(&unrelated, &access)
                .unwrap_err()
                .to_string(),
            "access source identity changed during publication"
        );

        let alias = directory.path().join("unexpected-alias");
        std::fs::hard_link(directory.path().join("source"), &alias).unwrap();
        assert_eq!(crate::fs::retained_file_info(&source).unwrap().links, 2);
        let error = crate::fs::verify_retained_file_access(&source, &access).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            std::fs::read(directory.path().join("source")).unwrap(),
            b"source bytes"
        );
        assert_eq!(std::fs::read(&alias).unwrap(), b"source bytes");
        assert!(!directory.path().join("published").exists());
    }

    #[test]
    fn replacement_rejects_wrong_parent_authority_before_mutation() {
        let temporary = tempfile::tempdir().unwrap();
        let source_dir = Directory::ensure_private(&temporary.path().join("source")).unwrap();
        let destination_dir =
            Directory::ensure_private(&temporary.path().join("destination")).unwrap();
        let mut candidate = source_dir.create_new(OsStr::new("candidate")).unwrap();
        candidate.write_all(b"new").unwrap();
        let destination = destination_dir.path().join("published");

        let (phase, _) =
            replace_open_destination(&candidate, &candidate, None, &destination).unwrap_err();
        assert_eq!(phase, PublicationPhase::Rejected);

        let wrong_parent = open(
            source_dir.path(),
            FILE_READ_ATTRIBUTES,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let (phase, _) =
            replace_open_destination(&wrong_parent, &candidate, None, &destination).unwrap_err();
        assert_eq!(phase, PublicationPhase::Rejected);

        let parent = open(
            destination_dir.path(),
            FILE_READ_ATTRIBUTES,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            NameRetention::Movable,
            None,
        )
        .unwrap();
        let filesystem_root = destination_dir.path().ancestors().last().unwrap();
        for (name, expected) in [
            (
                filesystem_root.to_path_buf(),
                "missing publication parent path",
            ),
            (
                destination_dir.path().join("invalid\0name"),
                "invalid native publication filename",
            ),
        ] {
            let (phase, error) =
                replace_open_destination(&parent, &candidate, None, &name).unwrap_err();
            assert_eq!(phase, PublicationPhase::Rejected);
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(error.to_string(), expected);
        }
        assert_eq!(
            std::fs::read(source_dir.path().join("candidate")).unwrap(),
            b"new"
        );
        assert!(!destination.exists());
    }

    #[test]
    fn an_unreserved_rename_under_a_reader_reports_the_native_sharing_violation() {
        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let source = OsStr::new("original");
        let target = OsStr::new("displaced");
        drop(parent.create_new(source).unwrap());
        let file = parent.read(source).unwrap();
        let pinned =
            Directory::open(parent.path(), Privacy::OwnerOnly, NameRetention::Pinned).unwrap();
        let _reader = pinned.read(source).unwrap();
        let error = parent
            .rename_file(&parent, source, &file, target, Publication::New)
            .unwrap_err();
        assert_eq!(error.operation, "native-move");
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.error().raw_os_error(), Some(32));
        parent.verify(source, &file).unwrap();
        assert!(!error.destination.try_exists().unwrap());
    }

    #[test]
    fn rename_reservation_requires_compatible_readers_until_released() {
        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let source = OsStr::new("original");
        let target = OsStr::new("displaced");
        let file = parent.create_new(source).unwrap();
        let pinned =
            Directory::open(parent.path(), Privacy::OwnerOnly, NameRetention::Pinned).unwrap();
        let reader = pinned.read(source).unwrap();
        assert_eq!(
            reserve_file_rename(&file).unwrap_err().raw_os_error(),
            Some(32)
        );
        drop(reader);

        let reservation = reserve_file_rename(&file).unwrap();
        assert_eq!(pinned.read(source).unwrap_err().raw_os_error(), Some(32));
        parent.verify(source, &file).unwrap();
        parent
            .rename_file(&parent, source, &file, target, Publication::New)
            .unwrap();
        parent.verify(target, &file).unwrap();
        assert_eq!(pinned.read(target).unwrap_err().raw_os_error(), Some(32));
        drop(reservation);
        drop(pinned.read(target).unwrap());
    }

    #[test]
    fn public_copy_and_remove_refuse_a_real_delete_sharing_blocker_before_effects() {
        use crate::fs::{copy_file_access, regular_file_info};

        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut source = parent.create_new(OsStr::new("source")).unwrap();
        source.write_all(b"source evidence").unwrap();
        let mut candidate = parent.create_new(OsStr::new("candidate")).unwrap();
        candidate.write_all(b"candidate evidence").unwrap();
        let source_identity = regular_file_info(&source).unwrap().identity;
        let candidate_identity = regular_file_info(&candidate).unwrap().identity;
        let source_access = security::file_access_token(source.as_handle()).unwrap();
        let candidate_access = security::file_access_token(candidate.as_handle()).unwrap();
        // A real read handle omitting DELETE sharing blocks any late DELETE
        // authority capture while allowing the already-owned data handles.
        let blocker = open(
            &parent.path().join("candidate"),
            GENERIC_READ | READ_CONTROL,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            NameRetention::Pinned,
            None,
        )
        .unwrap();
        let copied = copy_file_access(&source, &candidate);
        let removed = parent.remove_file(OsStr::new("candidate"), candidate.try_clone().unwrap());
        let source_after = security::file_access_token(source.as_handle()).unwrap();
        let candidate_after = security::file_access_token(candidate.as_handle()).unwrap();
        drop(blocker);

        let copy_error = copied
            .err()
            .expect("DELETE capture must refuse the held blocker");
        let remove_error = removed.unwrap_err();
        assert_eq!(copy_error.raw_os_error(), Some(32));
        assert_eq!(remove_error.phase, PublicationPhase::Rejected);
        assert_eq!(remove_error.identity, Some(candidate_identity));
        assert_eq!(remove_error.error.raw_os_error(), Some(32));
        assert_eq!(
            regular_file_info(&source).unwrap().identity,
            source_identity
        );
        assert_eq!(
            regular_file_info(&candidate).unwrap().identity,
            candidate_identity
        );
        assert_eq!(source_after, source_access);
        assert_eq!(candidate_after, candidate_access);
        assert_eq!(
            fs::read(parent.path().join("source")).unwrap(),
            b"source evidence"
        );
        assert_eq!(
            fs::read(parent.path().join("candidate")).unwrap(),
            b"candidate evidence"
        );
        drop((source, candidate));
        parent.remove_tree().unwrap();
    }

    #[test]
    fn public_readonly_removal_is_uncertain_and_preserves_the_exact_file() {
        use crate::fs::regular_file_info;

        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut file = parent.create_new(OsStr::new("readonly")).unwrap();
        file.write_all(b"readonly evidence").unwrap();
        let identity = regular_file_info(&file).unwrap().identity;
        let original_permissions = file.metadata().unwrap().permissions();
        let mut readonly = original_permissions.clone();
        readonly.set_readonly(true);
        file.set_permissions(readonly).unwrap();
        let result = parent.remove_file(OsStr::new("readonly"), file.try_clone().unwrap());
        let after = regular_file_info(&file);
        let remained_readonly = file
            .metadata()
            .map(|metadata| metadata.permissions().readonly());
        let bytes = fs::read(parent.path().join("readonly"));
        file.set_permissions(original_permissions).unwrap();
        drop(file);
        parent.remove_tree().unwrap();

        let error = result.unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.identity, Some(identity));
        assert_eq!(error.error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(after.unwrap().identity, identity);
        assert!(remained_readonly.unwrap());
        assert_eq!(bytes.unwrap(), b"readonly evidence");
    }

    #[test]
    fn empty_root_removal_distinguishes_pinned_refusal_from_movable_pending_deletion() {
        let temporary = tempfile::tempdir().unwrap();
        let pinned_path = temporary.path().join("pinned-root");
        let root = Directory::ensure_private(&pinned_path).unwrap();
        let identity = root.identity();
        let blocker =
            Directory::open(&pinned_path, Privacy::OwnerOnly, NameRetention::Pinned).unwrap();
        let refused = root.remove_tree();
        let still_present = fs::symlink_metadata(&pinned_path);
        let retained_identity = blocker.identity();
        drop(blocker);
        Directory::open(&pinned_path, Privacy::OwnerOnly, NameRetention::Movable)
            .unwrap()
            .remove_tree()
            .unwrap();

        let pending_path = temporary.path().join("pending-root");
        let root = Directory::ensure_private(&pending_path).unwrap();
        let pending_identity = root.identity();
        let retained =
            Directory::open(&pending_path, Privacy::OwnerOnly, NameRetention::Movable).unwrap();
        let pending = root.remove_tree();
        let pending_namespace = fs::symlink_metadata(&pending_path);
        drop(retained);
        let completed = fs::symlink_metadata(&pending_path);

        let rejected = refused.unwrap_err();
        assert_eq!(rejected.phase, PublicationPhase::Rejected);
        assert_eq!(rejected.identity, Some(identity));
        assert_eq!(rejected.descendant, None);
        assert_eq!(retained_identity, identity);
        assert!(still_present.unwrap().is_dir());
        let uncertain = pending.unwrap_err();
        assert_eq!(uncertain.phase, PublicationPhase::Uncertain);
        assert_eq!(uncertain.identity, Some(pending_identity));
        assert_eq!(uncertain.descendant, None);
        match pending_namespace {
            Ok(metadata) => assert!(metadata.is_dir()),
            Err(error) => assert_ne!(error.kind(), io::ErrorKind::NotFound),
        }
        assert_eq!(completed.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn pinned_descendant_refusal_preserves_partial_removal_and_exact_authority() {
        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        parent
            .create_new(OsStr::new("adjacent"))
            .unwrap()
            .write_all(b"adjacent evidence")
            .unwrap();
        let root_path = parent.path().join("root");
        let child_path = root_path.join("child");
        let root = Directory::ensure_private(&root_path).unwrap();
        let child = Directory::ensure_private(&child_path).unwrap();
        child
            .create_new(OsStr::new("payload"))
            .unwrap()
            .write_all(b"removed before child unlink")
            .unwrap();
        let root_before = refusal_object_state(&root.anchor().file).unwrap();
        let child_before = refusal_object_state(&child.anchor().file).unwrap();
        drop(child);
        let blocker =
            Directory::open(&child_path, Privacy::OwnerOnly, NameRetention::Pinned).unwrap();

        // There is one descendant at each level: the payload is removed before
        // native DELETE sharing refuses its now-empty pinned directory. No
        // sibling enumeration order or injected filesystem error is involved.
        let outcome = root.remove_tree();
        let root_after = Directory::open(&root_path, Privacy::OwnerOnly, NameRetention::Movable)
            .and_then(|retained| refusal_object_state(&retained.anchor().file));
        let child_after = refusal_object_state(&blocker.anchor().file);
        let payload_after = fs::symlink_metadata(child_path.join("payload"));
        let adjacent_after = fs::read(parent.path().join("adjacent"));
        drop(blocker);
        let cleaned_root = Directory::open(&root_path, Privacy::OwnerOnly, NameRetention::Movable)
            .map(|retained| retained.remove_tree());
        let cleaned_parent = parent.remove_tree();
        let cleaned_fixture = temporary.close();

        let failure = outcome.unwrap_err();
        assert_eq!(failure.phase, PublicationPhase::Uncertain);
        assert_eq!(failure.identity, Some(root_before.0.identity));
        assert_eq!(failure.path, root_path);
        assert_eq!(failure.descendant, Some(PathBuf::from("child")));
        assert_eq!(failure.error.raw_os_error(), Some(32));
        let root_after = root_after.unwrap();
        let child_after = child_after.unwrap();
        assert_eq!(root_after.0.identity, root_before.0.identity);
        assert_eq!(child_after.0.identity, child_before.0.identity);
        assert!(root_after.1 && child_after.1);
        assert_eq!(root_after.2, root_before.2, "root ACL changed on refusal");
        assert_eq!(
            child_after.2, child_before.2,
            "child ACL changed on refusal"
        );
        assert_eq!(payload_after.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(adjacent_after.unwrap(), b"adjacent evidence");
        cleaned_root.unwrap().unwrap();
        cleaned_parent.unwrap();
        cleaned_fixture.unwrap();
    }

    fn refusal_object_state(file: &File) -> io::Result<(FileInfo, bool, Vec<u8>)> {
        let metadata = info(file)?;
        Ok((
            metadata.file,
            metadata.directory,
            security::file_access_token(file.as_handle())?,
        ))
    }

    #[test]
    fn public_object_admission_refuses_actual_file_directory_type_mismatches() {
        use crate::fs::regular_file_info;

        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut file = parent.create_new(OsStr::new("file")).unwrap();
        file.write_all(b"file admission evidence").unwrap();
        let child = parent
            .create_private_directory(OsStr::new("child"))
            .unwrap();
        let mut payload = child.create_new(OsStr::new("payload")).unwrap();
        payload.write_all(b"directory admission evidence").unwrap();
        let directory_file = open_directory(None, child.path(), NameRetention::Movable).unwrap();
        let before = [
            refusal_object_state(&file).unwrap(),
            refusal_object_state(&directory_file).unwrap(),
            refusal_object_state(&payload).unwrap(),
        ];
        let file_admission = regular_file_info(&directory_file);
        let directory_admission = Directory::open(
            &parent.path().join("file"),
            Privacy::Inherited,
            NameRetention::Movable,
        );
        let after = [
            refusal_object_state(&file),
            refusal_object_state(&directory_file),
            refusal_object_state(&payload),
        ];
        let bytes = [
            fs::read(parent.path().join("file")),
            fs::read(child.path().join("payload")),
        ];
        // Even an unexpectedly admitted object must release its fixture handles
        // before cleanup. Keep only its success/error observation.
        let directory_admission = directory_admission.map(drop);
        drop((file, payload, directory_file, child));
        parent.remove_tree().unwrap();

        let error = file_admission.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(error.to_string(), "expected a regular disk file");
        let error = directory_admission.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(error.to_string(), "expected a regular directory");
        for (actual, expected) in after.into_iter().zip(before) {
            assert_eq!(actual.unwrap(), expected);
        }
        assert_eq!(bytes[0].as_ref().unwrap(), b"file admission evidence");
        assert_eq!(bytes[1].as_ref().unwrap(), b"directory admission evidence");
    }

    #[test]
    fn native_removal_refuses_real_wrong_types_and_retained_expected_identities() {
        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut first = parent.create_new(OsStr::new("first")).unwrap();
        first.write_all(b"first retained evidence").unwrap();
        let mut second = parent.create_new(OsStr::new("second")).unwrap();
        second.write_all(b"second retained evidence").unwrap();
        let directory = parent
            .create_private_directory(OsStr::new("directory"))
            .unwrap();
        let other_directory = parent
            .create_private_directory(OsStr::new("other-directory"))
            .unwrap();
        let held_directory =
            open_directory(None, directory.path(), NameRetention::Movable).unwrap();
        let before = [
            refusal_object_state(&first).unwrap(),
            refusal_object_state(&second).unwrap(),
            refusal_object_state(&held_directory).unwrap(),
            refusal_object_state(&other_directory.anchor().file).unwrap(),
        ];
        let outcomes = [
            remove_regular(
                &parent.path().join("first"),
                held_directory.try_clone().unwrap(),
                directory.identity(),
            ),
            remove_regular(
                &parent.path().join("first"),
                first.try_clone().unwrap(),
                before[1].0.identity,
            ),
            remove_empty_directory(
                directory.path(),
                first.try_clone().unwrap(),
                before[0].0.identity,
            ),
            remove_empty_directory(
                directory.path(),
                held_directory.try_clone().unwrap(),
                other_directory.identity(),
            ),
        ];
        let after = [
            refusal_object_state(&first),
            refusal_object_state(&second),
            refusal_object_state(&held_directory),
            refusal_object_state(&other_directory.anchor().file),
        ];
        let bytes = [
            fs::read(parent.path().join("first")),
            fs::read(parent.path().join("second")),
        ];
        let directory_names = [
            fs::symlink_metadata(directory.path()),
            fs::symlink_metadata(other_directory.path()),
        ];
        drop((first, second, held_directory, directory, other_directory));
        parent.remove_tree().unwrap();

        for (index, outcome) in outcomes.into_iter().enumerate() {
            let (phase, error) = outcome.unwrap_err();
            assert_eq!(phase, PublicationPhase::Rejected, "guard {index}");
            assert_eq!(
                error.kind(),
                io::ErrorKind::PermissionDenied,
                "guard {index}"
            );
            assert_eq!(
                error.to_string(),
                if index < 2 {
                    "retained file no longer has the expected identity"
                } else {
                    "retained directory no longer has the expected identity"
                },
                "guard {index}"
            );
        }
        for (actual, expected) in after.into_iter().zip(before) {
            assert_eq!(actual.unwrap(), expected);
        }
        for metadata in directory_names {
            assert!(metadata.unwrap().is_dir());
        }
        assert_eq!(bytes[0].as_ref().unwrap(), b"first retained evidence");
        assert_eq!(bytes[1].as_ref().unwrap(), b"second retained evidence");
    }

    #[test]
    fn native_named_removal_refuses_a_different_real_retained_file() {
        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut named = parent.create_new(OsStr::new("named")).unwrap();
        named.write_all(b"named removal evidence").unwrap();
        let mut other = parent.create_new(OsStr::new("other")).unwrap();
        other.write_all(b"other retained evidence").unwrap();
        let before = [
            refusal_object_state(&named).unwrap(),
            refusal_object_state(&other).unwrap(),
        ];
        let result = remove(
            &parent.anchor().file,
            &parent.path().join("named"),
            other.try_clone().unwrap(),
        );
        let after = [refusal_object_state(&named), refusal_object_state(&other)];
        let bytes = [
            fs::read(parent.path().join("named")),
            fs::read(parent.path().join("other")),
        ];
        drop((named, other));
        parent.remove_tree().unwrap();

        let (phase, error) = result.unwrap_err();
        assert_eq!(phase, PublicationPhase::Rejected);
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            error.to_string(),
            "removal name no longer identifies the held object"
        );
        for (actual, expected) in after.into_iter().zip(before) {
            assert_eq!(actual.unwrap(), expected);
        }
        assert_eq!(bytes[0].as_ref().unwrap(), b"named removal evidence");
        assert_eq!(bytes[1].as_ref().unwrap(), b"other retained evidence");
    }

    #[test]
    fn native_replacement_refuses_a_missing_leaf_under_the_exact_existing_parent() {
        let temporary = tempfile::tempdir().unwrap();
        let source_dir = Directory::ensure_private(&temporary.path().join("source")).unwrap();
        let destination_dir =
            Directory::ensure_private(&temporary.path().join("destination")).unwrap();
        let mut candidate = source_dir.create_new(OsStr::new("candidate")).unwrap();
        candidate
            .write_all(b"unpublished candidate evidence")
            .unwrap();
        let mut adjacent = destination_dir.create_new(OsStr::new("adjacent")).unwrap();
        adjacent.write_all(b"untouched adjacent evidence").unwrap();
        let before = [
            refusal_object_state(&candidate).unwrap(),
            refusal_object_state(&adjacent).unwrap(),
            refusal_object_state(&destination_dir.anchor().file).unwrap(),
        ];
        // `..` has an existing, retained parent but no publication filename.
        // The guard must reject it before constructing a native rename record.
        let destination = destination_dir.path().join("..");
        let result = replace_open_destination(
            &destination_dir.anchor().file,
            &candidate,
            None,
            &destination,
        );
        let after = [
            refusal_object_state(&candidate),
            refusal_object_state(&adjacent),
            refusal_object_state(&destination_dir.anchor().file),
        ];
        let names = [
            source_dir.verify(OsStr::new("candidate"), &candidate),
            destination_dir.verify(OsStr::new("adjacent"), &adjacent),
        ];
        let bytes = [
            fs::read(source_dir.path().join("candidate")),
            fs::read(destination_dir.path().join("adjacent")),
        ];
        drop((candidate, adjacent));
        let removed_source = source_dir.remove_tree();
        let removed_destination = destination_dir.remove_tree();
        removed_source.unwrap();
        removed_destination.unwrap();

        let (phase, error) = result.unwrap_err();
        assert_eq!(phase, PublicationPhase::Rejected);
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(error.to_string(), "missing publication filename");
        for (actual, expected) in after.into_iter().zip(before) {
            assert_eq!(actual.unwrap(), expected);
        }
        for name in names {
            name.unwrap();
        }
        assert_eq!(
            bytes[0].as_ref().unwrap(),
            b"unpublished candidate evidence"
        );
        assert_eq!(bytes[1].as_ref().unwrap(), b"untouched adjacent evidence");
    }
}
