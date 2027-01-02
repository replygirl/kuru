//! Checked local filesystem operations. These guards retain object identity;
//! they are not a sandbox against another process running as the same user.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::{Component, Path, PathBuf};

mod exclusion;

pub use exclusion::DirectoryExclusion;

#[cfg(unix)]
#[path = "fs/unix.rs"]
mod native;
#[cfg(windows)]
#[path = "fs/windows.rs"]
mod native;

#[cfg(windows)]
pub use native::is_sharing_violation;

/// Test-only seam inside checked tree removal, invoked on every enumerated
/// entry after the enumeration observes its name and before any handle on that
/// name is opened. It exists so a test can make an enumerated entry disappear
/// in exactly the window a completing pending delete uses on Windows.
#[cfg(test)]
pub(crate) mod enumeration_seam {
    use std::cell::RefCell;

    thread_local! {
        static OBSERVER: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
    }

    /// Removes the installed observer, keeping the seam local to one test.
    pub(crate) struct Installed;

    impl Drop for Installed {
        fn drop(&mut self) {
            OBSERVER.with(|slot| slot.borrow_mut().take());
        }
    }

    pub(crate) fn install(observer: impl FnMut() + 'static) -> Installed {
        OBSERVER.with(|slot| *slot.borrow_mut() = Some(Box::new(observer)));
        Installed
    }

    pub(crate) fn observe() {
        OBSERVER.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut()
                && let Some(observer) = slot.as_mut()
            {
                observer();
            }
        });
    }
}

/// Full native identity, meaningful while its associated handle remains open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileIdentity {
    volume: u64,
    object: [u8; 16],
}

impl FileIdentity {
    /// Rebind a recorded child to the volume of this open parent. Only
    /// Unix mount numbers may change. Callers must verify the result
    /// against a fresh child handle before using that handle.
    pub fn current_child_key(self, mut recorded: [u8; 24]) -> Option<[u8; 24]> {
        let current = self.volume.to_le_bytes();
        if cfg!(unix) {
            recorded[..8].copy_from_slice(&current);
        }
        (recorded[..8] == current).then_some(recorded)
    }

    /// Full identity for caller-owned lock keys: little-endian volume followed
    /// by all sixteen opaque object-ID bytes. Only the retained handle makes
    /// this identity authoritative; an old serialized key cannot prove liveness.
    pub fn to_bytes(self) -> [u8; 24] {
        let mut bytes = [0; 24];
        bytes[..8].copy_from_slice(&self.volume.to_le_bytes());
        bytes[8..].copy_from_slice(&self.object);
        bytes
    }

    /// The part of this identity that a host keeps across restarts, for binding
    /// a private record to its directory. A Unix device number can change at
    /// each mount, so it is omitted there: an object with the same inode number
    /// on another filesystem matches. Windows keeps its volume serial number.
    pub fn to_persistent_bytes(self) -> [u8; 24] {
        #[cfg(unix)]
        let stable = Self { volume: 0, ..self };
        #[cfg(windows)]
        let stable = self;
        stable.to_bytes()
    }

    /// The same object as another mount or restart could report it.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn on_volume(self, volume: u64) -> Self {
        Self { volume, ..self }
    }
}

/// Information obtained from a regular disk file's actual open handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileInfo {
    pub identity: FileIdentity,
    pub links: u64,
    pub len: u64,
}

/// An exclusive advisory lock held for a single operation.
#[must_use = "dropping the guard releases the lock"]
#[derive(Debug)]
pub struct FileLock(File);

impl FileLock {
    /// Acquire once without waiting. Verify the held file's name after acquisition.
    pub fn try_exclusive(file: File) -> Result<Self, std::fs::TryLockError> {
        file.try_lock()?;
        Ok(Self(file))
    }

    pub fn file(&self) -> &File {
        &self.0
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // On Unix a child between fork and exec may hold a duplicate of the
        // open file description. Unlock before close so the lock ends here.
        // If unlocking fails, closing the file remains the fallback.
        let _ = self.0.unlock();
    }
}

/// Opaque access-policy capture from one retained regular-file handle.
pub struct FileAccessToken {
    bytes: Vec<u8>,
    source_identity: FileIdentity,
    staged_identity: FileIdentity,
    replacement: Option<File>,
}

/// Copy the access policy of a checked regular file onto a newly staged file.
/// Callers must keep the staged file behind a private directory until publish:
/// this operation can intentionally grant ordinary project access.
pub fn copy_file_access(source: &File, staged: &File) -> io::Result<FileAccessToken> {
    let source_identity = checked_file(source)?.identity;
    let staged_identity = checked_file(staged)?.identity;
    let bytes = native::file_access_token(source)?;
    // Retain the exact private stage's replacement authority before copying an
    // ordinary target DACL that may deliberately omit DELETE on the file.
    let replacement = native::prepare_file_replacement(staged)?;
    native::copy_file_access(source, staged)?;
    let token = FileAccessToken {
        bytes,
        source_identity,
        staged_identity,
        replacement,
    };
    verify_file_access(source, &token)?;
    Ok(token)
}

/// Detect a source access-policy change on the same retained handle. A
/// replaced source may have zero links after publication; any new alias is
/// still refused. This does not lock out an external ACL writer.
pub fn verify_file_access(source: &File, expected: &FileAccessToken) -> io::Result<()> {
    let info = regular_file_info(source)?;
    if info.identity != expected.source_identity {
        return Err(denied("access source identity changed during publication"));
    }
    if info.links > 1 {
        return Err(denied("access source gained another hardlink"));
    }
    if native::file_access_token(source)? != expected.bytes {
        return Err(denied("file access policy changed during publication"));
    }
    Ok(())
}

/// Verify the same source policy after publication using only its already-held
/// handle. Windows POSIX replacement can retire that object with zero links;
/// ordinary name-based admission and the pre-publication check remain strict.
pub fn verify_retained_file_access(source: &File, expected: &FileAccessToken) -> io::Result<()> {
    let info = retained_file_info(source)?;
    if info.identity != expected.source_identity {
        return Err(denied("access source identity changed during publication"));
    }
    if info.links > 1 {
        return Err(denied("access source gained another hardlink"));
    }
    let current = native::file_access_token(source)?;
    if current != expected.bytes {
        // A Windows POSIX replacement can remove the last name of the exact
        // retained source and clear inherited-ACE provenance. Only that one
        // bit may differ, and only after the kernel reports delete-pending with
        // zero links. Every live and pre-publication check remains byte-exact.
        #[cfg(windows)]
        if info.links == 0 && native::retired_access_matches(source, &expected.bytes, &current)? {
            return Ok(());
        }
        return Err(denied("file access policy changed during publication"));
    }
    Ok(())
}

/// After a checked move into the destination parent, restore the source's
/// inheritance behavior through the still-retained published file handle.
/// A caller must not settle its effect as applied until this succeeds.
pub fn finalize_file_access(source: &File, published: &File) -> io::Result<()> {
    // A replaced source can have zero links after the checked publication,
    // while its retained handle still carries the access policy we copied.
    // It was checked before publication; reject any newly linked alias.
    if retained_file_info(source)?.links > 1 {
        return Err(denied("access source gained another hardlink"));
    }
    checked_file(published)?;
    native::finalize_file_access(source, published)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Privacy {
    /// Ordinary files inherit their containing directory's access policy.
    Inherited,
    /// Only the current process user may receive access grants.
    OwnerOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameRetention {
    /// Permit legitimate renames while ownership handles remain open.
    Movable,
    /// Windows denies delete sharing; Unix detects substitution on verification.
    Pinned,
}

/// Holds DELETE access so new readers must share it. This does not pin the
/// name, prevent writes or authorize a move without the usual identity checks.
#[cfg(windows)]
#[derive(Debug)]
#[must_use = "keep the reservation until the rename has finished"]
pub struct RenameReservation {
    _access: File,
}

/// Reserve rename access to this exact regular file without moving it.
/// An existing incompatible reader causes a sharing violation before effects.
#[cfg(windows)]
pub fn reserve_file_rename(file: &File) -> io::Result<RenameReservation> {
    checked_file(file)?;
    Ok(RenameReservation {
        _access: native::reopen_for_rename(file)?,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Publication {
    New,
    ReplaceRegular,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PublicationPhase {
    /// Validation or a definitely unsuccessful native move rejected publication.
    Rejected,
    /// A move may have happened; reconcile identity/receipts before retrying.
    Uncertain,
}

/// A publication error never initiates rollback or removes either object.
#[derive(Debug)]
pub struct PublicationError {
    pub phase: PublicationPhase,
    pub source_identity: Option<FileIdentity>,
    pub destination: PathBuf,
    operation: &'static str,
    error: io::Error,
}

impl PublicationError {
    pub fn error(&self) -> &io::Error {
        &self.error
    }
}

impl std::fmt::Display for PublicationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:?} publication during {} at {}: {}",
            self.phase,
            self.operation,
            self.destination.display(),
            self.error
        )
    }
}

impl std::error::Error for PublicationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Removal consumes the caller's file handle so Windows can finish ordinary
/// deletion. An uncertain result requires reconciliation; it never authorizes
/// deleting a new object which subsequently occupies the same name.
///
/// Absence is the intended outcome of a removal, never a rejection: a target
/// that is already gone when a checked removal reaches it - an enumerated entry
/// whose pending delete completed, or a root removed by an earlier attempt -
/// completes that removal. Denied and uncertain results keep their meaning, and
/// `path` always names the tree root, never the descendant that failed.
///
/// `descendant` names the entry a checked tree removal was acting on when it
/// failed, relative to `path`: the entry itself, or the directory whose
/// enumeration failed. It is `None` when the failure concerns the root or the
/// removal of a single file. It is a locator for reporting only and confers no
/// authority over that name.
#[derive(Debug)]
pub struct RemovalError {
    pub phase: PublicationPhase,
    pub identity: Option<FileIdentity>,
    pub path: PathBuf,
    pub descendant: Option<PathBuf>,
    error: io::Error,
}

impl std::fmt::Display for RemovalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:?} removal at {}: {}",
            self.phase,
            self.path.display(),
            self.error
        )
    }
}

impl std::error::Error for RemovalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

#[derive(Debug)]
struct Anchor {
    path: PathBuf,
    file: File,
    identity: FileIdentity,
}

/// A checked directory and retained handles for its structural ancestors.
#[derive(Debug)]
pub struct Directory {
    anchors: Vec<Anchor>,
    #[cfg(target_os = "macos")]
    authority_volume: std::sync::OnceLock<Option<[u8; 16]>>,
    privacy: Privacy,
    retention: NameRetention,
}

#[derive(Clone, Copy)]
enum OpenMode {
    Read,
    ReadWrite,
    New,
    Lock,
}

#[derive(Clone, Copy)]
enum MissingDirectory {
    Reject,
    CreatePrivate,
    RetainAncestor,
}

struct ObjectInfo {
    file: FileInfo,
    directory: bool,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn denied(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn not_found(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, message)
}

/// The source of [`Directory::verify`]'s replaced-name denial: the name now
/// identifies another regular file that passed every check the held one did.
/// Its kind, message and debug form match the plain denial it replaces.
struct NameReplaced;

const NAME_REPLACED: &str = "file name no longer identifies the held object";

impl std::fmt::Display for NameReplaced {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(NAME_REPLACED)
    }
}

impl std::fmt::Debug for NameReplaced {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(NAME_REPLACED, formatter)
    }
}

impl std::error::Error for NameReplaced {}

/// Whether `error` is [`Directory::verify`] finding its name replaced by
/// another private regular file, as distinct from every denial of an object.
pub fn is_name_replaced(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|source| source.is::<NameReplaced>())
}

// Preserve the strict denial for all callers. Only a reader that can
// discard its complete snapshot can use this as evidence of displacement.
struct UnlinkedFile(&'static str);

impl std::fmt::Display for UnlinkedFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::fmt::Debug for UnlinkedFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0, formatter)
    }
}

impl std::error::Error for UnlinkedFile {}

/// Strict inspection denied a regular file that Windows marked for deletion
/// with zero remaining links. A subsequent open must pass all ordinary checks.
pub fn is_unlinked_file_denial(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|source| source.is::<UnlinkedFile>())
}

/// Child operations take one literal native component, preserving Unix names.
pub fn validate_component(name: &OsStr) -> io::Result<()> {
    let mut parts = Path::new(name).components();
    if !matches!(parts.next(), Some(Component::Normal(value)) if value == name)
        || parts.next().is_some()
    {
        return Err(invalid("expected one literal filename component"));
    }
    if name.as_encoded_bytes().contains(&0) {
        return Err(invalid("NUL in filename component"));
    }
    #[cfg(windows)]
    {
        let value = name.to_string_lossy();
        if value.contains(['/', '\\', ':']) || value.ends_with(['.', ' ']) {
            return Err(invalid("ambiguous Windows filename component"));
        }
        let base = value
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|prefix| {
            base.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        }) {
            return Err(invalid("reserved Windows device filename"));
        }
    }
    Ok(())
}

fn component(name: &OsStr) -> io::Result<()> {
    validate_component(name)
}

/// Metadata inspection reports hardlink identity; checked opens reject links.
pub fn regular_file_info(file: &File) -> io::Result<FileInfo> {
    let info = native::info(file)?;
    if info.directory {
        return Err(denied("expected a regular disk file"));
    }
    Ok(info.file)
}

/// Inspect an already-retained file handle after a checked publication.
///
/// Windows may mark the displaced object delete-pending while its handle still
/// supplies its exact identity and access policy. This metadata-only query is
/// not an admission check for a new source, destination, or writable file.
pub fn retained_file_info(file: &File) -> io::Result<FileInfo> {
    let info = native::retained_info(file)?;
    if info.directory {
        return Err(denied("expected a regular disk file"));
    }
    Ok(info.file)
}

pub fn require_private(file: &File) -> io::Result<()> {
    native::require_private(file)
}

/// Seal a newly written private payload as owner-readable, optionally executable.
pub fn seal_private(file: &File, executable: bool) -> io::Result<()> {
    checked_file(file)?;
    require_private(file)?;
    native::seal_private(file, executable)
}

/// Set ordinary executable access, preserving Windows inherited ACL policy.
pub fn make_executable(file: &File) -> io::Result<()> {
    checked_file(file)?;
    native::make_executable(file)
}

fn checked_file(file: &File) -> io::Result<FileInfo> {
    single_link(regular_file_info(file)?)
}

/// An unlinked regular file is not found; one with another hardlink is denied.
fn single_link(info: FileInfo) -> io::Result<FileInfo> {
    if info.links == 0 {
        return Err(not_found("regular file was unlinked"));
    }
    if info.links > 1 {
        return Err(denied("regular file must have exactly one hardlink"));
    }
    Ok(info)
}

impl Directory {
    pub fn open(path: &Path, privacy: Privacy, retention: NameRetention) -> io::Result<Self> {
        Self::open_inner(path, privacy, retention, MissingDirectory::Reject)
    }

    /// Create missing directories privately, without changing existing access.
    pub fn ensure_private(path: &Path) -> io::Result<Self> {
        Self::open_inner(
            path,
            Privacy::OwnerOnly,
            NameRetention::Movable,
            MissingDirectory::CreatePrivate,
        )
    }

    fn open_inner(
        path: &Path,
        privacy: Privacy,
        retention: NameRetention,
        missing: MissingDirectory,
    ) -> io::Result<Self> {
        if !path.is_absolute()
            || path
                .components()
                .any(|part| matches!(part, Component::ParentDir))
        {
            return Err(invalid(
                "checked directory requires an absolute path without parent components",
            ));
        }
        let path = native::normalize(path)?;
        let mut paths: Vec<_> = path.ancestors().map(Path::to_path_buf).collect();
        paths.reverse();
        let mut anchors: Vec<Anchor> = Vec::with_capacity(paths.len());
        for path in paths {
            if let Some(name) = path.file_name() {
                component(name)?;
            }
            let parent = anchors.last().map(|anchor| &anchor.file);
            let file = match native::open_directory(parent, &path, retention) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => match missing {
                    MissingDirectory::Reject => return Err(error),
                    MissingDirectory::RetainAncestor if parent.is_some() => break,
                    MissingDirectory::RetainAncestor => return Err(error),
                    MissingDirectory::CreatePrivate => {
                        match native::create_directory(
                            parent.ok_or_else(|| invalid("cannot create a volume root"))?,
                            &path,
                        ) {
                            Ok(()) => (),
                            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                            Err(error) => return Err(error),
                        }
                        native::open_directory(parent, &path, retention)?
                    }
                },
                Err(error) => return Err(error),
            };
            let info = native::info(&file)?;
            if !info.directory {
                return Err(denied("expected a regular directory"));
            }
            anchors.push(Anchor {
                path,
                file,
                identity: info.file.identity,
            });
        }
        let directory = Self {
            anchors,
            #[cfg(target_os = "macos")]
            authority_volume: std::sync::OnceLock::new(),
            privacy,
            retention,
        };
        if privacy == Privacy::OwnerOnly {
            directory.check_private()?;
        }
        Ok(directory)
    }

    fn anchor(&self) -> &Anchor {
        #[expect(
            clippy::expect_used,
            reason = "Every checked absolute directory retains at least its opened root. Missing paths may stop only after opening a parent. Only consuming removal takes an anchor."
        )]
        let root = self.anchors.last().expect("an absolute path has a root");
        root
    }

    pub fn path(&self) -> &Path {
        &self.anchor().path
    }

    /// Read the kernel spelling of this retained directory for macOS policy matching.
    #[cfg(target_os = "macos")]
    pub fn policy_path(&self) -> io::Result<PathBuf> {
        self.revalidate()?;
        Self::policy_anchor(self.anchor())
    }

    #[cfg(target_os = "macos")]
    fn policy_anchor(anchor: &Anchor) -> io::Result<PathBuf> {
        use std::os::unix::ffi::OsStringExt;
        let name = rustix::fs::getpath(&anchor.file)?;
        let path = PathBuf::from(std::ffi::OsString::from_vec(name.into_bytes()));
        let observed = Self::open(&path, Privacy::Inherited, NameRetention::Pinned)?;
        if observed.identity() != anchor.identity {
            return Err(denied("directory changed while selecting a policy path"));
        }
        Ok(path)
    }

    pub fn identity(&self) -> FileIdentity {
        self.anchor().identity
    }

    /// Durable binding for a checked workspace decision. Keep using
    /// `identity` for live object comparisons and lock ownership.
    pub fn authority_key(&self) -> [u8; 24] {
        self.authority_key_for(self.identity())
    }

    /// Bind a checked source to this retained directory's volume only
    /// when its own device matches. Other mounts retain their native key.
    pub fn authority_key_for(&self, identity: FileIdentity) -> [u8; 24] {
        #[cfg(target_os = "macos")]
        if identity.volume == self.identity().volume
            && identity.object[..8] != [0; 8]
            && let Some(uuid) = self
                .authority_volume
                .get_or_init(|| native::volume_uuid(&self.anchor().file))
        {
            // APFS file numbers occupy the first eight object bytes. The
            // final eight bytes of a legacy Unix key are always zero.
            let mut key = [0; 24];
            key[..16].copy_from_slice(uuid);
            key[16..].copy_from_slice(&identity.object[..8]);
            return key;
        }
        identity.to_bytes()
    }

    /// Persist changes observed through this exact retained directory.
    /// Recovery uses this after proving a publication effect whose sync failed.
    #[cfg(unix)]
    pub fn sync(&self) -> io::Result<()> {
        self.revalidate()?;
        self.anchor().file.sync_all()?;
        self.revalidate()
    }

    /// Refuse unrecognized names in this exact retained Unix directory.
    /// Stops at the first unknown entry without loading its bytes or inventory.
    #[cfg(unix)]
    pub fn require_known_entries(&self, allowed: &[&OsStr]) -> io::Result<()> {
        self.revalidate()?;
        native::require_known_entries(&self.anchor().file, allowed)?;
        self.revalidate()
    }

    /// Check that a held ordinary file belongs to the effective user and its
    /// retained parent permits replacement. This creates nothing and conveys
    /// no authority across subsequent filesystem changes.
    #[cfg(unix)]
    pub fn require_owned_replacement(&self, name: &OsStr, file: &File) -> io::Result<()> {
        self.verify(name, file)?;
        native::require_owned_replacement(&self.anchor().file, file)
    }

    fn check_private(&self) -> io::Result<()> {
        let files: Vec<_> = self.anchors.iter().map(|anchor| &anchor.file).collect();
        native::private_chain(&files)
    }

    /// Reopen each retained pathname and verify that it still resolves to the
    /// native objects held by this capability.
    ///
    /// This detects a replacement observed at this check. It does not bind a
    /// later pathname-based child working directory atomically to the retained
    /// directory, and it is not a sandbox or authorization decision.
    pub fn revalidate(&self) -> io::Result<()> {
        let mut parent = None;
        for held in &self.anchors {
            let current = native::open_directory(parent.as_ref(), &held.path, self.retention)?;
            let info = native::info(&current)?;
            if !info.directory || info.file.identity != held.identity {
                return Err(denied("directory name or ancestor identity changed"));
            }
            parent = Some(current);
        }
        if self.privacy == Privacy::OwnerOnly {
            self.check_private()?;
        }
        Ok(())
    }

    /// Verify that a separately opened directory handle refers to this exact
    /// retained directory and that its retained pathname is still current.
    pub fn verify_handle(&self, handle: &File) -> io::Result<()> {
        let info = native::info(handle)?;
        if !info.directory || info.file.identity != self.identity() {
            return Err(denied("handle does not identify the retained directory"));
        }
        self.revalidate()
    }

    /// Whether this directory is the held ancestor or lies beneath it, using
    /// full native identities rather than case-sensitive pathname prefixes.
    /// Both retained directory paths must still identify their original objects.
    pub fn is_within(&self, ancestor: &Directory) -> io::Result<bool> {
        self.revalidate()?;
        ancestor.revalidate()?;
        Ok(self
            .anchors
            .iter()
            .any(|anchor| anchor.identity == ancestor.identity()))
    }

    /// Exclusively create a protected private child, even under an ordinary
    /// installation directory. Existing names are never adopted or repaired.
    pub fn create_private_directory(&self, name: &OsStr) -> io::Result<Directory> {
        component(name)?;
        self.revalidate()?;
        let path = self.path().join(name);
        native::create_directory(&self.anchor().file, &path)?;
        self.revalidate()?;
        Self::open(&path, Privacy::OwnerOnly, NameRetention::Movable)
    }

    fn open_regular(
        &self,
        name: &OsStr,
        mode: OpenMode,
        inspect: impl FnOnce(&File) -> io::Result<FileInfo>,
    ) -> io::Result<(File, FileInfo)> {
        component(name)?;
        self.revalidate()?;
        let privacy = if matches!(mode, OpenMode::Lock) {
            Privacy::OwnerOnly
        } else {
            self.privacy
        };
        if privacy == Privacy::OwnerOnly {
            self.check_private()?;
        }
        let file = native::open_file(
            &self.anchor().file,
            &self.path().join(name),
            mode,
            privacy,
            self.retention,
        )?;
        let info = inspect(&file)?;
        if privacy == Privacy::OwnerOnly {
            require_private(&file)?;
        }
        self.revalidate()?;
        Ok((file, info))
    }

    fn open_file(&self, name: &OsStr, mode: OpenMode) -> io::Result<File> {
        self.open_regular(name, mode, checked_file)
            .map(|(file, _)| file)
    }

    /// Inspect a regular entry without following links. Multiple hard links
    /// are visible for alias detection. This grants no handle or read access.
    pub fn file_info(&self, name: &OsStr) -> io::Result<FileInfo> {
        self.open_regular(name, OpenMode::Read, regular_file_info)
            .map(|(_, info)| info)
    }

    pub fn read(&self, name: &OsStr) -> io::Result<File> {
        self.open_file(name, OpenMode::Read)
    }

    /// Open an existing checked file without truncation.
    pub fn read_write(&self, name: &OsStr) -> io::Result<File> {
        self.open_file(name, OpenMode::ReadWrite)
    }

    pub fn create_new(&self, name: &OsStr) -> io::Result<File> {
        self.open_file(name, OpenMode::New)
    }

    /// Opens a stable private lock object; callers own locking and bounded waits.
    pub fn lock_file(&self, name: &OsStr) -> io::Result<File> {
        self.open_file(name, OpenMode::Lock)
    }

    /// Call after locking and before using an object whose name must be stable.
    ///
    /// The held handle is inspected as a retained one: a POSIX replacement of
    /// its name, which on Windows leaves it delete-pending with no link, reads
    /// as unlinked (`NotFound`) on every platform, while a delete-pending
    /// object that still has a link stays denied. A name that now identifies
    /// another object is denied only after that object passed the same checked
    /// read, so [`is_name_replaced`] never matches a non-regular, hardlinked or
    /// non-private replacement.
    pub fn verify(&self, name: &OsStr, file: &File) -> io::Result<()> {
        let held = single_link(retained_file_info(file)?)?;
        let current = self.read(name)?;
        if held.identity != checked_file(&current)?.identity {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                NameReplaced,
            ));
        }
        Ok(())
    }

    /// Remove exactly one checked regular file and consume its held handle.
    /// Success means namespace disappearance was observed after closing our
    /// handles. Other live handles or mapped images can leave removal uncertain.
    /// This does not change ACLs/attributes, recursively delete, or retry.
    pub fn remove_file(&self, name: &OsStr, file: File) -> Result<(), RemovalError> {
        self.remove_file_then(name, file, || Ok(()))
    }

    /// Remove this checked directory and every checked descendant. This
    /// consumes the held root so native Windows deletion can complete. The
    /// caller owns inventory and retry policy; a possible partial deletion is
    /// reported as uncertain and never authorizes selecting a new pathname.
    pub fn remove_tree(self) -> Result<(), RemovalError> {
        self.remove_owned_tree(
            #[cfg(unix)]
            false,
        )
    }

    /// Discard an owner-private scratch tree after its process group is gone.
    /// Unlike checked store removal, this can unlink symlinks and sockets as
    /// names under a held directory. It never follows them.
    #[cfg(unix)]
    pub fn remove_scratch_tree(self) -> Result<(), RemovalError> {
        self.remove_owned_tree(true)
    }

    fn remove_owned_tree(self, #[cfg(unix)] scratch: bool) -> Result<(), RemovalError> {
        let identity = self.identity();
        let path = self.path().to_path_buf();
        let [.., parent, _] = self.anchors.as_slice() else {
            return Err(RemovalError {
                phase: PublicationPhase::Rejected,
                identity: Some(identity),
                path,
                descendant: None,
                error: invalid("cannot remove a filesystem root"),
            });
        };
        let name = path.file_name().ok_or_else(|| RemovalError {
            phase: PublicationPhase::Rejected,
            identity: Some(identity),
            path: path.clone(),
            descendant: None,
            error: invalid("missing directory name"),
        })?;
        component(name).map_err(|error| RemovalError {
            phase: PublicationPhase::Rejected,
            identity: Some(identity),
            path: path.clone(),
            descendant: None,
            error,
        })?;
        if self.privacy != Privacy::OwnerOnly {
            return Err(RemovalError {
                phase: PublicationPhase::Rejected,
                identity: Some(identity),
                path,
                descendant: None,
                error: denied("checked tree removal requires an owner-private root"),
            });
        }
        if self.retention != NameRetention::Movable {
            return Err(RemovalError {
                phase: PublicationPhase::Rejected,
                identity: Some(identity),
                path,
                descendant: None,
                error: denied("checked tree removal requires a movable root handle"),
            });
        }
        self.revalidate().map_err(|error| RemovalError {
            phase: PublicationPhase::Rejected,
            identity: Some(identity),
            path: path.clone(),
            descendant: None,
            error,
        })?;
        let retention = self.retention;
        let rejected = |error| RemovalError {
            phase: PublicationPhase::Rejected,
            identity: Some(identity),
            path: path.clone(),
            descendant: None,
            error,
        };
        let parent = parent.file.try_clone().map_err(rejected)?;
        let mut anchors = self.anchors;
        let root = anchors
            .pop()
            .ok_or_else(|| rejected(invalid("missing retained root")))?;
        #[cfg(windows)]
        let ancestor_paths: Vec<_> = anchors
            .iter()
            .map(|anchor| (anchor.path.as_path(), anchor.identity))
            .collect();
        // The native walk keeps `at` on the entry it is acting on, relative to
        // the root, and leaves it empty once every descendant is gone.
        let mut at = PathBuf::new();
        let removal = native::remove_tree(
            &parent,
            #[cfg(windows)]
            &ancestor_paths,
            #[cfg(windows)]
            &path,
            #[cfg(unix)]
            scratch,
            name,
            root.file,
            identity,
            &mut at,
        );
        removal.map_err(|(phase, error)| RemovalError {
            phase,
            identity: Some(identity),
            path: path.clone(),
            descendant: (!at.as_os_str().is_empty()).then_some(at),
            error,
        })?;
        Self::revalidate_ancestors(&anchors, retention).map_err(|error| RemovalError {
            phase: PublicationPhase::Uncertain,
            identity: Some(identity),
            path,
            descendant: None,
            error,
        })
    }

    fn revalidate_ancestors(anchors: &[Anchor], retention: NameRetention) -> io::Result<()> {
        let mut parent = None;
        for held in anchors {
            let current = native::open_directory(parent.as_ref(), &held.path, retention)?;
            let info = native::info(&current)?;
            if !info.directory || info.file.identity != held.identity {
                return Err(denied("directory ancestor identity changed during removal"));
            }
            parent = Some(current);
        }
        Ok(())
    }

    fn remove_file_then(
        &self,
        name: &OsStr,
        file: File,
        after_remove: impl FnOnce() -> io::Result<()>,
    ) -> Result<(), RemovalError> {
        let identity = checked_file(&file).ok().map(|info| info.identity);
        let path = self.path().join(name);
        let failure = |phase, error| RemovalError {
            phase,
            identity,
            path: path.clone(),
            descendant: None,
            error,
        };
        self.verify(name, &file)
            .map_err(|error| failure(PublicationPhase::Rejected, error))?;
        native::remove(&self.anchor().file, &path, file)
            .map_err(|(phase, error)| failure(phase, error))?;
        after_remove().map_err(|error| failure(PublicationPhase::Uncertain, error))?;
        self.revalidate()
            .map_err(|error| failure(PublicationPhase::Uncertain, error))?;
        match self.read(name) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(failure(PublicationPhase::Uncertain, error)),
            Ok(_) => Err(failure(
                PublicationPhase::Uncertain,
                denied("removed name is still occupied"),
            )),
        }
    }

    pub fn publish_file(
        &self,
        source: &Directory,
        name: &OsStr,
        file: &File,
        destination: &OsStr,
        policy: Publication,
    ) -> Result<(), PublicationError> {
        self.transfer_file_then(
            (source, name, file),
            destination,
            policy,
            true,
            None,
            || Ok(()),
        )
    }

    /// Publish a staged file whose ordinary access policy was copied through
    /// [`copy_file_access`]. The opaque token retains the exact private stage's
    /// narrow Windows replacement authority across that DACL transition.
    pub fn publish_file_with_access(
        &self,
        source: &Directory,
        name: &OsStr,
        file: &File,
        access: &FileAccessToken,
        destination: &OsStr,
        policy: Publication,
    ) -> Result<(), PublicationError> {
        self.transfer_file_then(
            (source, name, file),
            destination,
            policy,
            true,
            Some(access),
            || Ok(()),
        )
    }

    /// Rename an unchanged existing file without flushing a read-only source.
    /// This retains the same validation and native write-through move contract
    /// as publication, but cannot establish durability for unwritten payloads.
    /// Newly written candidates and receipts must use `publish_file` instead.
    pub fn rename_file(
        &self,
        source: &Directory,
        name: &OsStr,
        file: &File,
        destination: &OsStr,
        policy: Publication,
    ) -> Result<(), PublicationError> {
        self.transfer_file_then(
            (source, name, file),
            destination,
            policy,
            false,
            None,
            || Ok(()),
        )
    }

    fn transfer_file_then(
        &self,
        (source, name, file): (&Directory, &OsStr, &File),
        destination: &OsStr,
        policy: Publication,
        flush_payload: bool,
        access: Option<&FileAccessToken>,
        after_move: impl FnOnce() -> io::Result<()>,
    ) -> Result<(), PublicationError> {
        let identity = checked_file(file).ok().map(|info| info.identity);
        let target = self.path().join(destination);
        let failure = |phase, operation, error| PublicationError {
            phase,
            source_identity: identity,
            destination: target.clone(),
            operation,
            error,
        };
        let preflight = || -> io::Result<()> {
            component(destination)?;
            source.verify(name, file)?;
            if let Some(access) = access
                && access.staged_identity != checked_file(file)?.identity
            {
                return Err(denied("copied access token belongs to another staged file"));
            }
            if self.privacy == Privacy::OwnerOnly {
                require_private(file)?;
            }
            self.revalidate()?;
            if source.identity().volume != self.identity().volume {
                return Err(invalid("publication must stay on the same volume"));
            }
            match self.read(destination) {
                Ok(existing) => {
                    if policy == Publication::New {
                        return Err(io::Error::new(
                            io::ErrorKind::AlreadyExists,
                            "publication target already exists",
                        ));
                    }
                    if Some(regular_file_info(&existing)?.identity) == identity {
                        return Err(invalid(
                            "publication source and destination are the same file",
                        ));
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            if flush_payload {
                file.sync_all()?;
            }
            Ok(())
        };
        preflight().map_err(|error| failure(PublicationPhase::Rejected, "preflight", error))?;
        native::publish(
            &source.anchor().file,
            &source.path().join(name),
            file,
            access.and_then(|access| access.replacement.as_ref()),
            &self.anchor().file,
            &target,
            policy,
        )
        .map_err(|(phase, error)| failure(phase, "native-move", error))?;
        after_move()
            .map_err(|error| failure(PublicationPhase::Uncertain, "postmove-completion", error))?;
        self.verify(destination, file)
            .map_err(|error| failure(PublicationPhase::Uncertain, "identity-verification", error))
    }

    /// Move a stopped directory to an absent name. The caller retains `source`
    /// across any uncertain result and owns process quiescence separately.
    /// Source and destination must have the same privacy policy: moving a
    /// directory does not convert its access policy or that of its descendants.
    pub fn move_new_directory(
        &self,
        source: &Directory,
        destination: &OsStr,
    ) -> Result<Directory, PublicationError> {
        let target = self.path().join(destination);
        let failure = |phase, operation, error| PublicationError {
            phase,
            source_identity: Some(source.identity()),
            destination: target.clone(),
            operation,
            error,
        };
        let preflight = || -> io::Result<&File> {
            component(destination)?;
            if source.privacy != self.privacy {
                return Err(invalid(
                    "directory publication cannot change privacy policy",
                ));
            }
            source.revalidate()?;
            self.revalidate()?;
            if source.identity().volume != self.identity().volume {
                return Err(invalid(
                    "directory publication must stay on the same volume",
                ));
            }
            let [.., parent, _] = source.anchors.as_slice() else {
                return Err(invalid("cannot publish a filesystem root"));
            };
            match std::fs::symlink_metadata(&target) {
                Ok(_) => Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "directory publication target exists",
                )),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(&parent.file),
                Err(error) => Err(error),
            }
        };
        let parent =
            preflight().map_err(|error| failure(PublicationPhase::Rejected, "preflight", error))?;
        native::publish(
            parent,
            source.path(),
            &source.anchor().file,
            None,
            &self.anchor().file,
            &target,
            Publication::New,
        )
        .map_err(|(phase, error)| failure(phase, "native-move", error))?;
        let result = Self::open(&target, source.privacy, source.retention)
            .map_err(|error| failure(PublicationPhase::Uncertain, "postmove-open", error))?;
        if result.identity() != source.identity() {
            return Err(failure(
                PublicationPhase::Uncertain,
                "identity-verification",
                denied("published directory identity changed"),
            ));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[cfg(target_os = "macos")]
    #[test]
    fn workspace_key_survives_mount_changes_only_on_the_original_volume() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let directory =
            Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let mut remounted =
            Directory::open(directory.path(), Privacy::Inherited, NameRetention::Movable)?;
        // Only the reported device number changes. Both descriptors still
        // refer to the same real filesystem object.
        remounted
            .anchors
            .last_mut()
            .ok_or_else(|| invalid("missing test directory"))?
            .identity
            .volume ^= 1;
        assert_ne!(directory.identity(), remounted.identity());
        assert_eq!(directory.authority_key(), remounted.authority_key());
        assert_ne!(directory.authority_key(), directory.identity().to_bytes());
        let ordinary = directory.create_new(OsStr::new("ordinary"))?;
        let file = regular_file_info(&ordinary)?.identity;
        let key = directory.authority_key_for(file);
        assert_ne!(key, directory.authority_key());
        let moved = FileIdentity {
            volume: remounted.identity().volume,
            ..file
        };
        assert_eq!(key, remounted.authority_key_for(moved));
        assert_eq!(directory.authority_key_for(moved), moved.to_bytes());

        let other = Directory::open(directory.path(), Privacy::Inherited, NameRetention::Movable)?;
        let mut foreign = [0; 16];
        foreign.copy_from_slice(&directory.authority_key()[..16]);
        foreign[0] ^= 1;
        assert!(other.authority_volume.set(Some(foreign)).is_ok());
        assert_ne!(other.authority_key(), directory.authority_key());
        let unsupported =
            Directory::open(directory.path(), Privacy::Inherited, NameRetention::Movable)?;
        assert!(unsupported.authority_volume.set(None).is_ok());
        assert_eq!(
            unsupported.authority_key(),
            unsupported.identity().to_bytes()
        );
        Ok(())
    }

    #[test]
    fn verify_handle_requires_the_current_directory_identity() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let parent = Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let directory = parent.create_private_directory(OsStr::new("checked"))?;
        let independent =
            Directory::open(directory.path(), Privacy::Inherited, NameRetention::Movable)?;
        directory.verify_handle(&independent.anchor().file)?;
        assert!(directory.verify_handle(&parent.anchor().file).is_err());
        let ordinary = parent.create_new(OsStr::new("ordinary"))?;
        assert!(directory.verify_handle(&ordinary).is_err());

        std::fs::rename(directory.path(), parent.path().join("moved"))?;
        assert!(directory.verify_handle(&independent.anchor().file).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn staged_access_token_rejects_a_held_source_mode_change() {
        use std::os::unix::fs::PermissionsExt;

        let temporary = tempfile::tempdir().unwrap();
        let parent =
            Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable).unwrap();
        let source = parent.create_new(OsStr::new("source")).unwrap();
        source
            .set_permissions(std::fs::Permissions::from_mode(0o600))
            .unwrap();
        let stage = parent
            .create_private_directory(OsStr::new("stage"))
            .unwrap();
        let candidate = stage.create_new(OsStr::new("payload")).unwrap();
        let token = copy_file_access(&source, &candidate).unwrap();
        source
            .set_permissions(std::fs::Permissions::from_mode(0o400))
            .unwrap();
        assert!(verify_file_access(&source, &token).is_err());
        assert_eq!(
            verify_retained_file_access(&source, &token)
                .unwrap_err()
                .to_string(),
            "file access policy changed during publication"
        );
        assert_eq!(
            std::fs::metadata(stage.path())
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0,
            "staged payload directory lost owner-only traversal"
        );
    }

    /// A private directory holding `record` open, after that object moved to
    /// `displaced`, where it keeps its one link, leaving `record` free.
    fn held_then_displaced() -> (tempfile::TempDir, Directory, File) {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let name = OsStr::new("record");
        directory
            .create_new(name)
            .unwrap()
            .write_all(b"held")
            .unwrap();
        let held = directory.read(name).unwrap();
        directory.verify(name, &held).unwrap();
        std::fs::rename(
            directory.path().join(name),
            directory.path().join("displaced"),
        )
        .unwrap();
        (temporary, directory, held)
    }

    #[test]
    fn verify_types_a_name_replaced_by_a_private_regular_file() {
        let (_temporary, directory, held) = held_then_displaced();
        let name = OsStr::new("record");
        directory
            .create_new(name)
            .unwrap()
            .write_all(b"successor")
            .unwrap();

        let error = directory.verify(name, &held).unwrap_err();
        assert!(is_name_replaced(&error), "{error:?}");
        let plain = denied("file name no longer identifies the held object");
        assert_eq!(error.kind(), plain.kind());
        assert_eq!(error.to_string(), plain.to_string());
        assert_eq!(format!("{error:?}"), format!("{plain:?}"));
        assert_eq!(error.raw_os_error(), None);
        assert!(!is_name_replaced(&plain), "{plain:?}");
    }

    #[test]
    fn verify_keeps_checked_read_denials_of_a_replacement_untyped() {
        let (_temporary, directory, held) = held_then_displaced();
        let name = OsStr::new("record");
        let path = directory.path().join(name);
        let refused = |what: &str| {
            let error = directory.verify(name, &held).unwrap_err();
            assert_eq!(
                error.kind(),
                io::ErrorKind::PermissionDenied,
                "{what}: {error:?}"
            );
            assert!(!is_name_replaced(&error), "{what}: {error:?}");
        };

        std::fs::create_dir(&path).unwrap();
        refused("a directory");
        std::fs::remove_dir(&path).unwrap();

        directory
            .create_new(OsStr::new("linked"))
            .unwrap()
            .write_all(b"linked")
            .unwrap();
        std::fs::hard_link(directory.path().join("linked"), &path).unwrap();
        let info = directory.file_info(name).unwrap();
        assert_eq!(info.links, 2);
        assert_eq!(info, directory.file_info(OsStr::new("linked")).unwrap());
        assert!(directory.read(name).is_err());
        refused("a hardlinked file");
        std::fs::remove_file(&path).unwrap();

        // The non-private object uses Unix modes, as the other privacy
        // fixtures outside the Windows security module do.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            directory
                .create_new(name)
                .unwrap()
                .write_all(b"shared")
                .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            refused("a non-private file");
        }
    }

    /// A held handle whose name a staged private file replaces, published the
    /// way checked records are (POSIX replacement), is unlinked on every
    /// platform: not denied, and not a replaced name.
    #[test]
    fn verify_reads_a_held_file_replaced_by_publication_as_unlinked() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let name = OsStr::new("record");
        directory
            .create_new(name)
            .unwrap()
            .write_all(b"held")
            .unwrap();
        let held = directory.read(name).unwrap();
        directory.verify(name, &held).unwrap();
        let stage = Directory::ensure_private(&directory.path().join("staging")).unwrap();
        let staged = OsStr::new("record.tmp");
        let mut successor = stage.create_new(staged).unwrap();
        successor.write_all(b"successor").unwrap();
        directory
            .publish_file(
                &stage,
                staged,
                &successor,
                name,
                Publication::ReplaceRegular,
            )
            .unwrap_or_else(|error| panic!("the successor did not publish: {error:?}"));

        assert_eq!(retained_file_info(&held).unwrap().links, 0);
        // Windows leaves the replaced object delete-pending, which the strict
        // inspection of a newly admitted handle refuses as denied.
        #[cfg(windows)]
        {
            let strict = regular_file_info(&held).unwrap_err();
            assert!(is_unlinked_file_denial(&strict));
            assert!(!is_name_replaced(&strict));
            let ordinary = denied(&strict.to_string());
            assert!(!is_unlinked_file_denial(&ordinary));
            assert_eq!(format!("{strict:?}"), format!("{ordinary:?}"));
            assert_eq!(strict.kind(), io::ErrorKind::PermissionDenied, "{strict:?}");
            assert_eq!(
                strict.to_string(),
                "filesystem object is pending deletion or has an invalid size"
            );
        }
        let error = directory.verify(name, &held).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error:?}");
        assert_eq!(error.to_string(), "regular file was unlinked");
        assert_eq!(error.raw_os_error(), None);
        assert!(!is_name_replaced(&error), "{error:?}");
        assert_eq!(
            std::fs::read(directory.path().join(name)).unwrap(),
            b"successor"
        );
    }

    #[test]
    fn checked_tree_removal_consumes_only_regular_private_descendants() {
        let temporary = tempfile::tempdir().unwrap();
        let root = Directory::ensure_private(&temporary.path().join("root")).unwrap();
        let nested = Directory::ensure_private(&root.path().join("nested")).unwrap();
        nested
            .create_new(OsStr::new("record"))
            .unwrap()
            .write_all(b"private bytes")
            .unwrap();
        // The descendant's checked handle would legitimately prevent native
        // Windows deletion, so close it before observing a successful tree
        // removal on every supported host.
        drop(nested);
        let outside = Directory::ensure_private(&temporary.path().join("outside")).unwrap();
        outside
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"outside bytes")
            .unwrap();
        drop(outside);

        root.remove_tree().unwrap();
        assert!(!temporary.path().join("root").exists());
        assert_eq!(
            std::fs::read(temporary.path().join("outside/sentinel")).unwrap(),
            b"outside bytes"
        );
    }

    #[test]
    fn checked_tree_removal_completes_when_an_enumerated_child_vanishes_first() {
        let temporary = tempfile::tempdir().unwrap();
        let root = Directory::ensure_private(&temporary.path().join("root")).unwrap();
        for name in ["first", "second"] {
            root.create_new(OsStr::new(name))
                .unwrap()
                .write_all(b"private bytes")
                .unwrap();
        }
        let outside = Directory::ensure_private(&temporary.path().join("outside")).unwrap();
        outside
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"outside bytes")
            .unwrap();
        drop(outside);
        // Delete an enumerated entry in the window between enumeration and the
        // handles this removal opens on it, the window a completing Windows
        // pending delete uses.
        let vanishing = temporary.path().join("root/first");
        let _seam = enumeration_seam::install(move || {
            let _ = std::fs::remove_file(&vanishing);
        });

        root.remove_tree().unwrap();
        assert!(!temporary.path().join("root").exists());
        assert_eq!(
            std::fs::read(temporary.path().join("outside/sentinel")).unwrap(),
            b"outside bytes"
        );
    }

    #[cfg(unix)]
    #[test]
    fn checked_tree_removal_rejects_a_symlink_descendant() {
        use std::os::unix::fs::symlink;

        let temporary = tempfile::tempdir().unwrap();
        let root = Directory::ensure_private(&temporary.path().join("root")).unwrap();
        let outside = Directory::ensure_private(&temporary.path().join("outside")).unwrap();
        outside
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"outside bytes")
            .unwrap();
        symlink(outside.path(), root.path().join("link")).unwrap();

        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert_eq!(error.descendant.as_deref(), Some(Path::new("link")));
        assert!(temporary.path().join("root/link").is_symlink());
        assert_eq!(
            std::fs::read(temporary.path().join("outside/sentinel")).unwrap(),
            b"outside bytes"
        );
    }

    #[cfg(unix)]
    #[test]
    fn checked_tree_removal_names_the_refusing_nested_descendant() {
        use std::os::unix::fs::symlink;

        let temporary = tempfile::tempdir().unwrap();
        let root = Directory::ensure_private(&temporary.path().join("root")).unwrap();
        let nested = Directory::ensure_private(&root.path().join("sub")).unwrap();
        let outside = Directory::ensure_private(&temporary.path().join("outside")).unwrap();
        symlink(outside.path(), nested.path().join("link")).unwrap();
        drop(nested);

        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert!(error.path.ends_with("root"), "{error}");
        assert_eq!(
            error.descendant.as_deref(),
            Some(Path::new("sub").join("link").as_path()),
            "the refusing entry is named relative to the tree root: {error}"
        );
        assert!(temporary.path().join("root/sub/link").is_symlink());
    }

    #[cfg(windows)]
    #[test]
    fn checked_tree_removal_names_a_held_nested_descendant() {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_READ: u32 = 0x0000_0001;
        const FILE_SHARE_WRITE: u32 = 0x0000_0002;

        let temporary = tempfile::tempdir().unwrap();
        let root = Directory::ensure_private(&temporary.path().join("root")).unwrap();
        let nested = Directory::ensure_private(&root.path().join("sub")).unwrap();
        nested
            .create_new(OsStr::new("held"))
            .unwrap()
            .write_all(b"held bytes")
            .unwrap();
        let held_path = nested.path().join("held");
        drop(nested);
        // Deny DELETE sharing, as a loaded image or a foreign scanner would;
        // the only entry of the only subdirectory refuses before anything is
        // removed, so the phase stays rejected.
        let holder = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&held_path)
            .unwrap();

        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected, "{error}");
        assert_eq!(error.error.raw_os_error(), Some(32), "{error}");
        assert!(error.path.ends_with("root"), "{error}");
        assert_eq!(
            error.descendant.as_deref(),
            Some(Path::new("sub").join("held").as_path()),
            "the refusing entry is named relative to the tree root: {error}"
        );
        assert!(held_path.is_file());
        drop(holder);
    }

    #[test]
    fn checked_tree_removal_rejects_a_replaced_root_without_touching_it() {
        let temporary = tempfile::tempdir().unwrap();
        let root_path = temporary.path().join("root");
        let root = Directory::ensure_private(&root_path).unwrap();
        root.create_new(OsStr::new("original"))
            .unwrap()
            .write_all(b"original bytes")
            .unwrap();
        let parked = temporary.path().join("parked-original");
        std::fs::rename(&root_path, &parked).unwrap();
        let replacement = Directory::ensure_private(&root_path).unwrap();
        replacement
            .create_new(OsStr::new("replacement"))
            .unwrap()
            .write_all(b"replacement bytes")
            .unwrap();

        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert_eq!(error.descendant, None, "a root failure names no descendant");
        assert_eq!(
            std::fs::read(root_path.join("replacement")).unwrap(),
            b"replacement bytes"
        );
        assert_eq!(
            std::fs::read(parked.join("original")).unwrap(),
            b"original bytes"
        );
    }

    #[test]
    fn checked_tree_removal_rejects_a_pinned_root_before_mutation() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("root");
        let root = Directory::ensure_private(&path).unwrap();
        root.create_new(OsStr::new("record"))
            .unwrap()
            .write_all(b"retained")
            .unwrap();
        let pinned = Directory::open(&path, Privacy::OwnerOnly, NameRetention::Pinned).unwrap();

        let error = pinned.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert_eq!(std::fs::read(path.join("record")).unwrap(), b"retained");
    }

    #[test]
    fn impossible_directory_move_preserves_native_error_and_source_identity() {
        let temporary = tempfile::tempdir().unwrap();
        let source = Directory::ensure_private(&temporary.path().join("source")).unwrap();
        source
            .create_new(OsStr::new("record"))
            .unwrap()
            .write_all(b"retained")
            .unwrap();
        let child = Directory::ensure_private(&source.path().join("child")).unwrap();
        // The preflight is valid, but the real OS cannot move an ancestor into
        // its own descendant. No injected OS error replaces this operation.
        let error = child
            .move_new_directory(&source, OsStr::new("impossible"))
            .unwrap_err();
        assert_eq!(error.operation, "native-move");
        assert_eq!(error.source_identity, Some(source.identity()));
        assert!(error.error().raw_os_error().is_some());
        assert_eq!(
            std::error::Error::source(&error)
                .unwrap()
                .downcast_ref::<io::Error>()
                .unwrap()
                .raw_os_error(),
            error.error().raw_os_error()
        );
        #[cfg(unix)]
        assert_eq!(error.phase, PublicationPhase::Rejected);
        #[cfg(windows)]
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert!(error.to_string().contains("during native-move"));
        assert_eq!(
            Directory::open(source.path(), Privacy::OwnerOnly, NameRetention::Movable)
                .unwrap()
                .identity(),
            source.identity()
        );
        assert_eq!(
            std::fs::read(source.path().join("record")).unwrap(),
            b"retained"
        );
        assert!(!child.path().join("impossible").exists());
    }

    #[test]
    fn removal_reconciles_completion_failures_without_touching_new_occupants() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let name = OsStr::new("retired");
        let file = directory.create_new(name).unwrap();
        let error = directory
            .remove_file_then(name, file, || Err(io::Error::other("completion failed")))
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert!(!directory.path().join(name).exists());
        let file = directory.create_new(name).unwrap();
        let error = directory
            .remove_file_then(name, file, || {
                directory.create_new(name)?.write_all(b"new occupant")
            })
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(
            std::fs::read(directory.path().join(name)).unwrap(),
            b"new occupant"
        );
    }

    #[test]
    fn a_real_move_retains_reconciliation_evidence_when_completion_fails() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut candidate = directory.create_new(OsStr::new("candidate")).unwrap();
        candidate.write_all(b"new committed bytes").unwrap();
        let identity = regular_file_info(&candidate).unwrap().identity;
        let error = directory
            .transfer_file_then(
                (&directory, OsStr::new("candidate"), &candidate),
                OsStr::new("published"),
                Publication::New,
                true,
                None,
                || {
                    Err(io::Error::other(
                        "controlled completion failure after actual native move",
                    ))
                },
            )
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.operation, "postmove-completion");
        assert_eq!(error.source_identity, Some(identity));
        assert_eq!(
            regular_file_info(&directory.read(OsStr::new("published")).unwrap())
                .unwrap()
                .identity,
            identity
        );
        assert!(!directory.path().join("candidate").exists());
        assert_eq!(
            std::fs::read(&error.destination).unwrap(),
            b"new committed bytes"
        );
        assert!(error.to_string().contains("controlled completion failure"));
        assert!(std::error::Error::source(&error).is_some());
    }
}

#[cfg(test)]
mod refusal_contracts {
    use super::*;
    use std::io::Write;

    #[test]
    fn retained_access_checks_reject_another_identity_and_new_aliases() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut source = directory.create_new(OsStr::new("source")).unwrap();
        source.write_all(b"policy source").unwrap();
        let stage = directory.create_new(OsStr::new("stage")).unwrap();
        let other = directory.create_new(OsStr::new("other")).unwrap();
        let token = copy_file_access(&source, &stage).unwrap();
        let error = verify_retained_file_access(&other, &token).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("source identity changed"));
        std::fs::hard_link(
            directory.path().join("source"),
            directory.path().join("alias"),
        )
        .unwrap();
        let error = verify_retained_file_access(&source, &token).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("another hardlink"));
        assert_eq!(
            std::fs::read(directory.path().join("alias")).unwrap(),
            b"policy source"
        );
        assert_eq!(checked_file(&stage).unwrap().links, 1);
        assert_eq!(
            retained_file_info(&directory.anchor().file)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn access_finalization_keeps_the_exact_published_file_and_source_policy() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut source = directory.create_new(OsStr::new("source")).unwrap();
        source.write_all(b"source remains").unwrap();
        let mut staged = directory.create_new(OsStr::new("stage")).unwrap();
        staged.write_all(b"published bytes").unwrap();
        let access = copy_file_access(&source, &staged).unwrap();
        let identity = checked_file(&staged).unwrap().identity;
        directory
            .publish_file_with_access(
                &directory,
                OsStr::new("stage"),
                &staged,
                &access,
                OsStr::new("published"),
                Publication::New,
            )
            .unwrap();
        finalize_file_access(&source, &staged).unwrap();
        verify_retained_file_access(&source, &access).unwrap();
        assert_eq!(
            checked_file(&directory.read(OsStr::new("published")).unwrap())
                .unwrap()
                .identity,
            identity
        );
        assert_eq!(
            std::fs::read(directory.path().join("source")).unwrap(),
            b"source remains"
        );
        assert_eq!(
            std::fs::read(directory.path().join("published")).unwrap(),
            b"published bytes"
        );
    }

    #[test]
    fn removal_completion_refuses_a_directory_occupant_without_deleting_it() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let name = OsStr::new("retired");
        let file = directory.create_new(name).unwrap();
        let error = directory
            .remove_file_then(name, file, || {
                let occupant = directory.create_private_directory(name)?;
                occupant
                    .create_new(OsStr::new("sentinel"))?
                    .write_all(b"new occupant")
            })
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.error.kind(), io::ErrorKind::PermissionDenied);
        assert!(!is_name_replaced(&error.error));
        assert_eq!(
            std::fs::read(directory.path().join("retired/sentinel")).unwrap(),
            b"new occupant"
        );
    }

    #[test]
    fn removal_completion_refuses_a_substituted_retained_parent() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let original = directory.path().to_path_buf();
        let moved = original.with_file_name("moved-private");
        let file = directory.create_new(OsStr::new("retired")).unwrap();
        let error = directory
            .remove_file_then(OsStr::new("retired"), file, || {
                std::fs::rename(&original, &moved)?;
                let replacement = Directory::ensure_private(&original)?;
                replacement
                    .create_new(OsStr::new("retired"))?
                    .write_all(b"replacement sentinel")
            })
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.error.kind(), io::ErrorKind::PermissionDenied);
        assert!(!moved.join("retired").exists());
        assert_eq!(
            std::fs::read(original.join("retired")).unwrap(),
            b"replacement sentinel"
        );
    }

    #[cfg(unix)]
    #[test]
    fn retained_inventory_and_replacement_authority_refuse_unknown_or_rebound_state() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        directory.require_known_entries(&[]).unwrap();
        let mut file = directory.create_new(OsStr::new("record")).unwrap();
        file.write_all(b"exact retained inventory").unwrap();
        directory
            .require_known_entries(&[OsStr::new("record")])
            .unwrap();
        directory
            .require_owned_replacement(OsStr::new("record"), &file)
            .unwrap();
        directory.sync().unwrap();
        let error = directory.require_known_entries(&[]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(error.to_string(), "unknown retained directory evidence");
        let displaced = directory.path().with_file_name("displaced");
        std::fs::rename(directory.path(), &displaced).unwrap();
        let replacement = Directory::ensure_private(directory.path()).unwrap();
        replacement
            .create_new(OsStr::new("record"))
            .unwrap()
            .write_all(b"replacement")
            .unwrap();
        for error in [
            directory
                .require_known_entries(&[OsStr::new("record")])
                .unwrap_err(),
            directory
                .require_owned_replacement(OsStr::new("record"), &file)
                .unwrap_err(),
            directory.sync().unwrap_err(),
        ] {
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }
        assert_eq!(
            std::fs::read(displaced.join("record")).unwrap(),
            b"exact retained inventory"
        );
        assert_eq!(
            std::fs::read(replacement.path().join("record")).unwrap(),
            b"replacement"
        );
    }

    #[cfg(unix)]
    #[test]
    fn tree_removal_reconciles_a_changed_ancestor_without_selecting_the_new_tree() {
        let temporary = tempfile::tempdir().unwrap();
        let parent = Directory::ensure_private(&temporary.path().join("parent")).unwrap();
        let original = parent.path().to_path_buf();
        let moved = original.with_file_name("moved-parent");
        let root = parent.create_private_directory(OsStr::new("root")).unwrap();
        root.create_new(OsStr::new("record"))
            .unwrap()
            .write_all(b"owned removable")
            .unwrap();
        drop(parent);
        let displaced = moved.clone();
        let replaced = original.clone();
        let mut first = true;
        let _seam = enumeration_seam::install(move || {
            if first {
                first = false;
                std::fs::rename(&replaced, &displaced).unwrap();
                let replacement = Directory::ensure_private(&replaced).unwrap();
                let root = replacement
                    .create_private_directory(OsStr::new("root"))
                    .unwrap();
                root.create_new(OsStr::new("sentinel"))
                    .unwrap()
                    .write_all(b"unrelated new tree")
                    .unwrap();
            }
        });
        let error = root.remove_tree().unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.descendant, None);
        assert_eq!(error.error.kind(), io::ErrorKind::PermissionDenied);
        assert!(!moved.join("root").exists());
        assert_eq!(
            std::fs::read(original.join("root/sentinel")).unwrap(),
            b"unrelated new tree"
        );
    }
}

#[cfg(test)]
mod publication_failure_contracts {
    use super::*;
    use std::io::Write;

    #[test]
    fn completed_move_with_a_new_occupant_retains_uncertain_identity_evidence() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("private")).unwrap();
        let mut candidate = directory.create_new(OsStr::new("candidate")).unwrap();
        candidate.write_all(b"owned candidate").unwrap();
        let identity = checked_file(&candidate).unwrap().identity;
        let error = directory
            .transfer_file_then(
                (&directory, OsStr::new("candidate"), &candidate),
                OsStr::new("published"),
                Publication::New,
                true,
                None,
                || {
                    std::fs::rename(
                        directory.path().join("published"),
                        directory.path().join("retained-original"),
                    )?;
                    directory
                        .create_new(OsStr::new("published"))?
                        .write_all(b"replacement occupant")
                },
            )
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Uncertain);
        assert_eq!(error.operation, "identity-verification");
        assert_eq!(error.source_identity, Some(identity));
        assert!(is_name_replaced(error.error()));
        assert_eq!(
            checked_file(&directory.read(OsStr::new("retained-original")).unwrap())
                .unwrap()
                .identity,
            identity
        );
        assert_eq!(
            std::fs::read(directory.path().join("retained-original")).unwrap(),
            b"owned candidate"
        );
        assert_eq!(
            std::fs::read(directory.path().join("published")).unwrap(),
            b"replacement occupant"
        );
        assert!(!directory.path().join("candidate").exists());
    }

    #[test]
    fn moving_a_directory_never_converts_its_privacy_contract() {
        for source_private in [false, true] {
            let temporary = tempfile::tempdir().unwrap();
            let source = Directory::ensure_private(&temporary.path().join("source")).unwrap();
            source
                .create_new(OsStr::new("sentinel"))
                .unwrap()
                .write_all(b"source privacy")
                .unwrap();
            let destination =
                Directory::ensure_private(&temporary.path().join("destination")).unwrap();
            let source = Directory::open(
                source.path(),
                if source_private {
                    Privacy::OwnerOnly
                } else {
                    Privacy::Inherited
                },
                NameRetention::Movable,
            )
            .unwrap();
            let destination = Directory::open(
                destination.path(),
                if source_private {
                    Privacy::Inherited
                } else {
                    Privacy::OwnerOnly
                },
                NameRetention::Movable,
            )
            .unwrap();
            let error = destination
                .move_new_directory(&source, OsStr::new("moved"))
                .unwrap_err();
            assert_eq!(error.phase, PublicationPhase::Rejected);
            assert_eq!(error.operation, "preflight");
            assert_eq!(error.error().kind(), io::ErrorKind::InvalidInput);
            assert!(!destination.path().join("moved").exists());
            source.revalidate().unwrap();
            assert_eq!(
                std::fs::read(source.path().join("sentinel")).unwrap(),
                b"source privacy"
            );
        }
    }
}

#[cfg(all(test, unix))]
mod volume_failure_contracts {
    use super::*;
    use std::io::Write;

    #[test]
    fn cross_volume_publication_refuses_before_any_source_or_destination_effect() {
        let temporary = tempfile::tempdir().unwrap();
        let source = Directory::ensure_private(&temporary.path().join("source")).unwrap();
        let mut payload = source.create_new(OsStr::new("payload")).unwrap();
        payload.write_all(b"retained cross-volume source").unwrap();
        let identity = checked_file(&payload).unwrap().identity;
        // /dev is inspected read-only. Establish the distinct volume before
        // invoking publication so neither operation can reach a native move.
        let destination =
            Directory::open(Path::new("/dev"), Privacy::Inherited, NameRetention::Pinned).unwrap();
        assert_ne!(source.identity().volume, destination.identity().volume);
        let name = format!(
            "kuru-{}-cross-volume",
            temporary.path().file_name().unwrap().to_str().unwrap(),
        );
        let target = destination.path().join(&name);
        assert_eq!(
            std::fs::symlink_metadata(&target).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        let error = destination
            .publish_file(
                &source,
                OsStr::new("payload"),
                &payload,
                OsStr::new(&name),
                Publication::New,
            )
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert_eq!(error.operation, "preflight");
        assert_eq!(error.error().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            error.error().to_string(),
            "publication must stay on the same volume"
        );
        assert_eq!(error.source_identity, Some(identity));
        let movable =
            Directory::open(source.path(), Privacy::Inherited, NameRetention::Movable).unwrap();
        let error = destination
            .move_new_directory(&movable, OsStr::new(&name))
            .unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert_eq!(error.operation, "preflight");
        assert_eq!(error.error().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            error.error().to_string(),
            "directory publication must stay on the same volume"
        );
        assert_eq!(error.source_identity, Some(movable.identity()));
        assert_eq!(
            std::fs::symlink_metadata(&target).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        destination.revalidate().unwrap();
        source.revalidate().unwrap();
        assert_eq!(
            checked_file(&source.read(OsStr::new("payload")).unwrap())
                .unwrap()
                .identity,
            identity
        );
        assert_eq!(
            std::fs::read(source.path().join("payload")).unwrap(),
            b"retained cross-volume source"
        );
    }
}

#[cfg(all(test, windows))]
mod windows_removal_authority_contracts {
    use super::*;
    use std::io::Write;

    #[test]
    fn consuming_removal_rejects_a_substituted_private_root_without_effects() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("private");
        let original = Directory::ensure_private(&path).unwrap();
        original
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"original evidence")
            .unwrap();
        let identity = original.identity();
        let retired = temporary.path().join("retired");
        std::fs::rename(&path, &retired).unwrap();
        let replacement = Directory::ensure_private(&path).unwrap();
        replacement
            .create_new(OsStr::new("sentinel"))
            .unwrap()
            .write_all(b"replacement evidence")
            .unwrap();
        let replacement_identity = replacement.identity();
        let result = original.remove_tree();
        let original_bytes = std::fs::read(retired.join("sentinel")).unwrap();
        let replacement_bytes = std::fs::read(path.join("sentinel")).unwrap();
        replacement.revalidate().unwrap();
        let current_identity = replacement.identity();
        replacement.remove_tree().unwrap();
        Directory::open(&retired, Privacy::OwnerOnly, NameRetention::Movable)
            .unwrap()
            .remove_tree()
            .unwrap();

        let error = result.unwrap_err();
        assert_eq!(error.phase, PublicationPhase::Rejected);
        assert_eq!(error.identity, Some(identity));
        assert_eq!(error.path, path);
        assert_eq!(error.descendant, None);
        assert_eq!(error.error.kind(), io::ErrorKind::PermissionDenied);
        assert_ne!(replacement_identity, identity);
        assert_eq!(current_identity, replacement_identity);
        assert_eq!(original_bytes, b"original evidence");
        assert_eq!(replacement_bytes, b"replacement evidence");
    }
}
