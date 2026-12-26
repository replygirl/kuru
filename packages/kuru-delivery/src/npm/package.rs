//! Produce the stable launcher and its exact, OS-filtered dependencies from
//! the same bytes measured for the release. No Node build step or npm hooks.

use super::NAME;
use crate::{
    release::{Version, verified_assets_with},
    targets::{self, Target},
};
use anyhow::{Context, Result, bail, ensure};
use flate2::{Compression, GzBuilder};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use serde_json::{Value, json};
use std::{fs::File, io::Write, path::Path};
use tar::{Builder, Header};

const LAUNCHER: &[u8] = include_bytes!("../../support/npm/kuru.cjs");
const LICENSE: &[u8] = include_bytes!("../../../../LICENSE");

fn platform(target: &Target) -> Result<(&'static str, &'static str)> {
    let os = match target.os {
        "macos" => "darwin",
        "linux" => "linux",
        "windows" => "win32",
        _ => bail!("unknown npm platform {}", target.os),
    };
    let cpu = match target.arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => bail!("unknown npm architecture {}", target.arch),
    };
    Ok((os, cpu))
}

fn manifest(version: &str) -> Value {
    json!({
        "name": NAME,
        "version": version,
        "license": env!("CARGO_PKG_LICENSE"),
        "repository": {"type":"git", "url":concat!("git+",env!("CARGO_PKG_REPOSITORY"),".git")},
        "description": "Kuru native command-line harness",
    })
}

fn append(output: &mut Builder<impl Write>, name: &str, mode: u32, bytes: &[u8]) -> Result<()> {
    let mut header = Header::new_ustar();
    header.set_size(bytes.len() as u64);
    header.set_mode(mode);
    header.set_mtime(0);
    output.append_data(&mut header, format!("package/{name}"), bytes)?;
    Ok(())
}

fn pack(output: &Path, metadata: &Value, name: &str, payload: &[u8]) -> Result<()> {
    let version = metadata["version"]
        .as_str()
        .context("missing npm package version")?;
    let file = File::create_new(output.join(format!("kuru-{version}.tgz")))?;
    let mut archive = Builder::new(
        GzBuilder::new()
            .mtime(0)
            .operating_system(255)
            .write(file, Compression::default()),
    );
    append(
        &mut archive,
        "package.json",
        0o644,
        &serde_json::to_vec(metadata)?,
    )?;
    append(&mut archive, "LICENSE", 0o644, LICENSE)?;
    append(&mut archive, name, 0o755, payload)?;
    archive.into_inner()?.finish()?.sync_all()?;
    Ok(())
}

fn launcher(output: &Path, version: Version) -> Result<()> {
    let mut wrapper = manifest(&version.to_string());
    wrapper["bin"] = json!({"kuru":"kuru.cjs"});
    wrapper["engines"] = json!({"node":"^22.15.0 || >=23.11.0"});
    wrapper["optionalDependencies"] = json!({});
    wrapper["kuruTargets"] = json!({});
    for target in targets::CATALOG {
        let (os, cpu) = platform(&target)?;
        let id = format!("{os}-{cpu}");
        wrapper["optionalDependencies"][format!("{NAME}-{id}")] =
            json!(format!("npm:{NAME}@{version}-{id}"));
        wrapper["kuruTargets"][id] = json!(target.triple);
    }
    pack(output, &wrapper, "kuru.cjs", LAUNCHER)
}

fn carrier(output: &Path, version: Version, target: &Target, bytes: &[u8]) -> Result<()> {
    let (os, cpu) = platform(target)?;
    let mut carrier = manifest(&format!("{version}-{os}-{cpu}"));
    carrier["os"] = json!([os]);
    carrier["cpu"] = json!([cpu]);
    if os == "linux" {
        carrier["libc"] = json!(["glibc"]);
    }
    carrier["kuruTarget"] = json!(target.triple);
    carrier["kuruBytes"] = json!(bytes.len());
    pack(
        output,
        &carrier,
        &format!("kuru-native/{}", target.executable),
        bytes,
    )
}

pub fn assemble(directory: &Path, version: Version, output: &Path) -> Result<()> {
    ensure!(
        version.0.iter().all(|&n| n <= 9_007_199_254_740_991),
        "version exceeds npm's exact integer range"
    );
    let name = output
        .file_name()
        .context("name the npm output directory")?;
    let parent = output.parent().context("missing npm output parent")?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let parent = Directory::open(
        &parent.canonicalize()?,
        Privacy::Inherited,
        NameRetention::Movable,
    )?;
    let temporary = tempfile::Builder::new()
        .prefix(".kuru-npm-")
        .tempdir_in(parent.path())?;
    let stage = Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
    verified_assets_with(directory, version, |triple, _, bytes| {
        carrier(stage.path(), version, targets::find(triple)?, bytes)
    })?;
    launcher(stage.path(), version)?;
    parent.move_new_directory(&stage, name)?;
    // The staged name no longer belongs to this operation.
    let _ = temporary.keep();
    Ok(())
}

/// Test inputs keep ordinary native CI and staged acceptance distinct.
/// Either one must match this host and supply the exact bytes under test.
#[cfg(feature = "test-support")]
pub enum NativeInput<'a> {
    Build(&'a Path),
    Release(&'a Path),
}

/// Reuse the publication encoders without packaging foreign executables on
/// every runner. A failed test owns and discards the entire temporary directory.
#[cfg(feature = "test-support")]
pub async fn assemble_host(
    input: NativeInput<'_>,
    triple: &str,
    version: Version,
    output: &Path,
) -> Result<Vec<u8>> {
    let target = targets::host()?;
    ensure!(
        triple == target.triple,
        "npm fixture target differs from host"
    );
    let bytes = match input {
        NativeInput::Build(path) => crate::archive::build_snapshot(path)?,
        NativeInput::Release(directory) => {
            ensure!(
                directory.is_absolute(),
                "expected an absolute candidate directory"
            );
            crate::archive::verified_binary(
                directory
                    .to_str()
                    .context("candidate directory is not UTF-8")?,
                &version.to_string(),
                triple,
            )
            .await?
        }
    };
    std::fs::create_dir(output)?;
    carrier(output, version, target, &bytes)?;
    launcher(output, version)?;
    Ok(bytes)
}
