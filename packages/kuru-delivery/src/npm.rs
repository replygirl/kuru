//! Carrier identity shared by the package builder and native update policy.

use anyhow::{Context, Result, ensure};
use kuru_platform::fs::regular_file_info;
use serde::Deserialize;
use std::{fs, io::Read, path::Path};

#[cfg(feature = "tooling")]
pub mod package;

const NAME: &str = "@replygirl/kuru";
pub(crate) const UPDATE: &str = "npm install -g @replygirl/kuru@latest";

#[derive(Deserialize)]
struct Carrier {
    name: Option<String>,
    #[serde(rename = "kuruTarget")]
    target: Option<String>,
}

/// The caller has resolved the actual executable. This check can refuse an
/// update but never authorizes one. No mutable prefix or Node environment is
/// trusted. A package manager can hard-link its read-only manifest.
pub(crate) fn owns(resolved: &Path) -> Result<bool> {
    let Some(bin) = resolved
        .parent()
        .filter(|path| path.ends_with("kuru-native"))
    else {
        return Ok(false);
    };
    let Some(root) = bin.parent() else {
        return Ok(false);
    };
    let manifest = root.join("package.json");
    let metadata = match fs::symlink_metadata(&manifest) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    ensure!(metadata.is_file(), "invalid native package manifest");
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            metadata.file_attributes() & 0x400 == 0,
            "reparse point in native package manifest"
        );
    }
    let file = fs::File::open(manifest)?;
    const LIMIT: u64 = 16 * 1024;
    ensure!(
        regular_file_info(&file)?.len <= LIMIT,
        "native package manifest is too large"
    );
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "native package manifest grew");
    let package: Carrier =
        serde_json::from_slice(&bytes).context("invalid native package manifest")?;
    Ok(package.name.as_deref() == Some(NAME) && package.target.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ownership_requires_the_carrier_files_even_at_an_unusual_prefix() -> Result<()> {
        let root = tempfile::tempdir()?;
        let exe = root.path().join("kuru-native/kuru");
        fs::create_dir(exe.parent().unwrap())?;
        fs::write(&exe, b"fixture")?;
        assert!(!owns(&exe)?);
        let path = root.path().join("package.json");
        for (name, target, expected) in [
            ("other", Some("example"), false),
            (NAME, None, false),
            (NAME, Some("example"), true),
        ] {
            fs::write(
                &path,
                serde_json::to_vec(&serde_json::json!({"name":name,"kuruTarget":target}))?,
            )?;
            assert_eq!(owns(&exe)?, expected);
        }
        assert!(!owns(&root.path().join("kuru-native-other/kuru"))?);
        fs::hard_link(&path, root.path().join("shared"))?;
        assert!(owns(&exe)?);
        fs::write(&path, b"{")?;
        assert!(owns(&exe).is_err());
        fs::write(path, [0; 16385])?;
        assert!(owns(&exe).is_err());
        Ok(())
    }
}
