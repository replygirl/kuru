use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy, regular_file_info};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    revision: String,
    bytes: u64,
    sha256: String,
}

fn embed_speech() -> Result<()> {
    println!("cargo::rerun-if-env-changed=KURU_DOLT_BUNDLE_DIR");
    println!("cargo::rerun-if-changed=../../packages/kuru-connectors/support/speech-model.json");
    let model: Model = serde_json::from_str(include_str!(
        "../../packages/kuru-connectors/support/speech-model.json"
    ))?;
    let hex = |s: &str, len| {
        s.len() == len
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    };
    ensure!(
        hex(&model.revision, 40)
            && hex(&model.sha256, 64)
            && (1..=32 * 1024 * 1024).contains(&model.bytes),
        "invalid offline speech model pin"
    );
    let path = match env::var_os("KURU_DOLT_BUNDLE_DIR") {
        Some(path) => PathBuf::from(path),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .context("missing workspace parent")?
            .join("target/kuru-bundles"),
    };
    ensure!(path.is_absolute(), "KURU_DOLT_BUNDLE_DIR must be absolute");
    let directory = Directory::open(&path, Privacy::Inherited, NameRetention::Pinned)?;
    let name = format!("{}.archive", model.sha256);
    println!("cargo::rerun-if-changed={}", path.join(&name).display());
    let mut file = directory.read(name.as_ref())?;
    let info = regular_file_info(&file)?;
    ensure!(
        info.links == 1 && info.len == model.bytes,
        "expected one complete speech model file"
    );
    let mut bytes = Vec::with_capacity(model.bytes as usize);
    (&mut file).take(model.bytes + 1).read_to_end(&mut bytes)?;
    directory.verify(name.as_ref(), &file)?;
    ensure!(
        bytes.len() as u64 == model.bytes
            && Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                == model.sha256,
        "speech model checksum mismatch"
    );
    let output = PathBuf::from(env::var_os("OUT_DIR").context("missing Cargo output path")?);
    fs::write(output.join("speech.bin"), bytes)?;
    Ok(())
}

fn main() -> Result<()> {
    embed_speech().context("prepare local speech with `mise run //packages/kuru-connectors:speech:prepare` or import the pinned model with --archive")?;
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // Embed the usage description in the standalone executable. Forward
        // the path separately so spaces and commas do not split the argument.
        let plist = Path::new(env!("CARGO_MANIFEST_DIR")).join("support/Info.plist");
        println!("cargo::rerun-if-changed=support/Info.plist");
        println!("cargo::rustc-link-arg-bin=kuru=-Wl,-sectcreate,__TEXT,__info_plist");
        println!("cargo::rustc-link-arg-bin=kuru=-Xlinker");
        println!("cargo::rustc-link-arg-bin=kuru={}", plist.display());
    }
    // The CLI has no dynamic plugin ABI. On macOS the debug linker otherwise
    // keeps a large export trie of Rust names even after stripping a private
    // packaging copy. Keep local debug symbols and LLVM coverage data intact.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var("PROFILE").as_deref() == Ok("debug")
    {
        println!("cargo::rustc-link-arg-bin=kuru=-Wl,-exported_symbol,_main");
    }
    Ok(())
}
