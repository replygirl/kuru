//! Only an explicitly requested source is opened. Return one document to
//! the normal approval path without extracting any archive entries.
use super::*;
use kuru_archive::tar_gz::{Archive, Limits};
use kuru_connectors::{MAX_PACKAGE_ARCHIVE_BYTES, PackageSource};
use kuru_core::extensions::{COLLECTION, INDEX_LIMIT, select_member};
use kuru_platform::fs::regular_file_info;

#[cfg(test)]
mod tests;

pub(super) fn read(
    source: &Path,
    selected: Option<&str>,
    excluded: &DirectoryExclusion,
) -> Result<Package> {
    let text = source.to_str().context("package source must be UTF-8")?;
    if text.starts_with("github:") || text.contains("://") {
        let remote = PackageSource::parse(text)?;
        // Package review and local file access run on the CLI's blocking worker.
        let bytes = tokio::runtime::Handle::current().block_on(remote.download())?;
        return from_archive(text, &bytes, remote.revision(), selected);
    }

    let info = std::fs::symlink_metadata(source)?;
    ensure!(
        info.is_dir() || info.is_file(),
        "expected a package directory or archive"
    );
    // Resolve aliases such as macOS /var in the parent, leaving the final
    // component to the checked directory or regular-file open.
    let absolute = std::path::absolute(source)?;
    let path = match (absolute.parent(), absolute.file_name()) {
        (Some(parent), Some(name)) => parent.canonicalize()?.join(name),
        _ => absolute.canonicalize()?,
    };
    let location = path.to_str().context("package source must be UTF-8")?;
    if info.is_dir() {
        let root = directory(&path, excluded)?;
        let index = local_file(&root, COLLECTION, INDEX_LIMIT, excluded)?;
        let document = local_file(&root, FILENAME, MAX_BYTES, excluded)?;
        if let Some(index) = index {
            ensure!(
                document.is_none(),
                "source declares both a package and a collection"
            );
            let member = select_member(&index, selected)?;
            let child = directory(&path.join(&member), excluded)
                .context("could not open collection member")?;
            ensure!(child.is_within(&root)?, "package left its collection");
            let bytes = local_file(&child, FILENAME, MAX_BYTES, excluded)?
                .context("missing collection member")?;
            root.revalidate()?;
            return prepare(location, &bytes, Some(&member));
        }
        return prepare(
            location,
            &document.context("could not safely open kuru-package.toml")?,
            selected,
        );
    }
    let parent = directory(path.parent().context("archive needs a parent")?, excluded)?;
    let file = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("invalid archive filename")?;
    let bytes = local_file(&parent, file, MAX_PACKAGE_ARCHIVE_BYTES, excluded)?
        .context("archive is missing")?;
    from_archive(location, &bytes, None, selected)
}

fn directory(path: &Path, excluded: &DirectoryExclusion) -> Result<Directory> {
    let dir = Directory::open(path, Privacy::Inherited, NameRetention::Pinned)?;
    ensure!(
        !excluded.excludes_directory(&dir)?,
        "package source overlaps private state"
    );
    Ok(dir)
}

fn local_file(
    parent: &Directory,
    name: &str,
    limit: usize,
    excluded: &DirectoryExclusion,
) -> Result<Option<Vec<u8>>> {
    ensure!(
        !excluded.excludes_path(&parent.path().join(name))?,
        "package source overlaps private state"
    );
    let file = match parent.read(name.as_ref()) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("could not safely open package source"),
    };
    let info = regular_file_info(&file)?;
    ensure!(info.links == 1, "linked package manifest or archive");
    ensure!(
        info.len <= limit as u64,
        "package source exceeds size limit"
    );
    let mut bytes = Vec::new();
    (&file).take((limit + 1) as u64).read_to_end(&mut bytes)?;
    parent.verify(name.as_ref(), &file)?;
    ensure!(
        bytes.len() as u64 == info.len,
        "package changed during read"
    );
    Ok(Some(bytes))
}

fn from_archive(
    location: &str,
    bytes: &[u8],
    revision: Option<&str>,
    selected: Option<&str>,
) -> Result<Package> {
    let archive = Archive::open(
        bytes,
        Limits {
            max_compressed_bytes: MAX_PACKAGE_ARCHIVE_BYTES,
            max_expanded_bytes: 32 * 1024 * 1024,
            max_records: 4096,
        },
    )
    .context("package archive unreadable. Use a gzip-compressed ustar archive of regular files and directories")?;
    if let Some(expected) = revision {
        ensure!(
            archive.comment() == Some(expected),
            "repository archive does not match the requested commit"
        );
    }

    // Repository exports wrap the tree in a directory. Remove one common
    // prefix at most. Never search arbitrary subdirectories for a manifest.
    let mut names = archive.names();
    let first = names.next().context("empty package archive")?;
    let prefix = first
        .split_once('/')
        .map(|(dir, _)| format!("{dir}/"))
        .filter(|prefix| names.all(|name| name.starts_with(prefix)))
        .unwrap_or_default();
    let index = archive.get(&format!("{prefix}{COLLECTION}"));
    let document = archive.get(&format!("{prefix}{FILENAME}"));
    if let Some(index) = index {
        ensure!(
            document.is_none(),
            "source declares both a package and a collection"
        );
        let member = select_member(index, selected)?;
        let data = archive
            .get(&format!("{prefix}{member}/{FILENAME}"))
            .context("missing collection member")?;
        return prepare(location, data, Some(&member));
    }
    prepare(
        location,
        document.context("archive has no package root")?,
        selected,
    )
}

fn prepare(location: &str, bytes: &[u8], expected: Option<&str>) -> Result<Package> {
    ensure!(bytes.len() <= MAX_BYTES, "package exceeds 256 KiB");
    let package = Package::prepare(
        location.to_owned(),
        std::str::from_utf8(bytes)?.into(),
        &crate::commands::built_in_names(),
    )?;
    ensure!(
        expected.is_none_or(|name| name == package.name()),
        "the selected document must keep the package name"
    );
    Ok(package)
}
