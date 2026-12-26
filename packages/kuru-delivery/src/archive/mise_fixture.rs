//! Only the ordinary offline mise test may need an oversized compiler image.
//! Explicit binaries and the separate staged candidate retain release checks.

use super::*;

const LICENSE: &[u8] = include_bytes!("../../../../LICENSE");
const README: &[u8] = include_bytes!("../../../../README.md");
// Same compiler snapshot allowance as embedded_runtime. Bound the entire
// expanded inventory here and retain the ordinary compressed limit.
const MAX_EXPANDED: usize = 2 * MAX_ARCHIVE_BYTES;
const MAX_IMAGE: usize = MAX_EXPANDED - LICENSE.len() - README.len();

pub fn package(
    cargo: &Path,
    explicit: Option<&Path>,
    target: &str,
    version: &str,
) -> Result<(Vec<u8>, String)> {
    let binary = explicit.unwrap_or(cargo);
    ensure!(
        binary.is_absolute(),
        "mise acceptance requires an absolute actual Kuru binary"
    );
    // Choose by inventory up front. A release packager error must never
    // turn into a retry with the fixture limits.
    if cfg!(debug_assertions)
        && explicit.is_none()
        && !fits_release_inventory(fs::symlink_metadata(binary)?.len())
    {
        return developer_zip(binary, crate::targets::find(target)?);
    }
    let root = tempfile::tempdir()?;
    let archive = super::package(binary, target, version, root.path())?;
    let bytes = fs::read(archive)?;
    let expected = digest(&bounded(
        File::open(binary)?,
        MAX_ARCHIVE_BYTES,
        "release executable",
    )?);
    Ok((bytes, expected))
}

/// Exposed to the cross-platform inventory check so it can compare a small
/// native executable against the production writer without shipping a giant fixture.
pub fn developer_zip(binary: &Path, target: &Target) -> Result<(Vec<u8>, String)> {
    ensure!(
        target.format == ArchiveFormat::Zip,
        "mise fixture requires a ZIP target"
    );
    ensure!(
        shell_support_marker(README)?,
        "missing shell support marker"
    );
    let parent = Directory::open(
        binary.parent().context("binary has no parent")?,
        Privacy::Inherited,
        NameRetention::Movable,
    )?;
    let name = binary.file_name().context("binary has no filename")?;
    let mut input = open_build_input(&parent, name)?;
    let before = regular_file_info(&input)?;
    ensure!(
        (1..=MAX_IMAGE as u64).contains(&before.len),
        "Cargo image outside mise fixture bound: {} bytes, maximum {MAX_IMAGE}",
        before.len
    );
    let mut bytes = vec![0; before.len as usize];
    input.read_exact(&mut bytes)?;
    verify_build_snapshot(&parent, name, &mut input, before, &bytes)?;
    let members = [
        (target.executable, bytes.as_slice(), true),
        ("LICENSE", LICENSE, false),
        ("README.md", README, false),
    ]
    .map(|(name, bytes, executable)| WriteMember {
        name,
        kind: MemberKind::File,
        bytes,
        executable,
    });
    let limits = Limits {
        max_expanded_bytes: MAX_EXPANDED as u64,
        ..zip_limits(MAX_ARCHIVE_BYTES)
    };
    Ok((zip::write(&members, limits)?, digest(&bytes)))
}
