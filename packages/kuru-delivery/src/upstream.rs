//! Maintainer-only verification of candidate Dolt archive pins. This path
//! never imports bytes into the prepared cache or changes the manifest.

use crate::bundle::{Manifest, ManifestAsset, Provenance, load_manifest};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, ffi::OsStr, io::Seek, path::Path};

const REPO: &str = "dolthub/dolt";
const PROVENANCE: &str = "https://slsa.dev/provenance/v1";

#[derive(Deserialize)]
struct Release {
    id: u64,
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

#[derive(Deserialize)]
struct Published {
    name: String,
    size: u64,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    attestations: Vec<Advertised>,
}

#[derive(Deserialize)]
struct Advertised {
    repository_id: u64,
}

/// Return one complete receipt only after checking every upstream target.
pub async fn check(manifest: &Path, archives: &Path) -> Result<String> {
    ensure!(
        std::env::var_os("GH_HOST").is_none_or(|host| host == "github.com"),
        "upstream verification requires github.com"
    );
    let directory = Directory::open(
        &std::path::absolute(archives)?,
        Privacy::Inherited,
        NameRetention::Pinned,
    )?;
    let pins = load_manifest(manifest)?;
    let command = async |args: &[&str]| {
        crate::release::provenance::github_report(
            crate::release::rooted_command(directory.path(), "gh").args(args),
        )
        .await
    };
    inspect(&directory, &pins, &command).await
}

async fn inspect(
    directory: &Directory,
    pins: &Manifest,
    gh: &impl AsyncFn(&[&str]) -> Result<String>,
) -> Result<String> {
    let tag = format!("v{}", pins.version);
    let base = format!("repos/{REPO}");
    let repository: u64 = gh(&["api", &base, "--jq", ".id"]).await?.parse()?;
    let release: Release =
        serde_json::from_str(&gh(&["api", &format!("{base}/releases/tags/{tag}")]).await?)?;
    ensure!(
        repository != 0
            && release.id != 0
            && release.tag_name == tag
            && !release.draft
            && !release.prerelease,
        "expected a public stable Dolt release for {tag}"
    );
    ensure!(
        gh(&["api", &format!("{base}/commits/{tag}"), "--jq", ".sha"]).await?
            == pins.upstream_commit,
        "Dolt release tag differs from the pinned source"
    );
    // Slurp pages, refusing a larger inventory instead of declaring absence
    // from just the first page. Never persist signed download URLs.
    let assets = format!("{base}/releases/{}/assets?per_page=100", release.id);
    let [assets]: [Vec<Published>; 1] =
        serde_json::from_str(&gh(&["api", &assets, "--paginate", "--slurp"]).await?)
            .context("expected one complete Dolt release asset page")?;
    let mut available = BTreeMap::new();
    for asset in assets {
        ensure!(
            !looks_signed(&asset.name),
            "Dolt advertises additional signature evidence. Review its format and verify before refreshing pins"
        );
        ensure!(
            available.insert(asset.name.clone(), asset).is_none(),
            "duplicate Dolt release asset"
        );
    }
    let mut receipt = Vec::new();
    for pin in &pins.assets {
        if pin.provenance == Provenance::Built {
            continue;
        }
        let name = format!("{}.{}", pin.stem, pin.format);
        let asset = available
            .remove(&name)
            .with_context(|| format!("missing Dolt asset {name}"))?;
        let url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
        ensure!(
            name.starts_with("dolt-")
                && asset.browser_download_url == url
                && pin.compressed_bytes == Some(asset.size)
                && asset
                    .digest
                    .is_none_or(|digest| digest == format!("sha256:{}", pin.archive_sha256)),
            "Dolt release metadata differs from {name} pins"
        );
        let leaf = OsStr::new(&name);
        let mut file = directory.read(leaf)?;
        pin.validate_upstream(&url, &mut file)?;
        directory.verify(leaf, &file)?;
        let count = verify(gh, repository, &name, pin, &pins.upstream_commit)
            .await
            .with_context(|| format!("check public Dolt evidence for {name}"))?;
        // A path-based verifier may have run. Recheck the retained input
        // and its name before associating that report with these bytes.
        file.rewind()?;
        pin.validate_upstream(&url, &mut file)?;
        directory.revalidate()?;
        directory.verify(leaf, &file)?;
        receipt.push(json!({
            "target": pin.target, "archive": name, "sha256": pin.archive_sha256,
            "evidence": match count {
                None => "no-public-listing",
                Some(0) => "none-found",
                Some(_) => "verified",
            },
            "verified_attestations": count.unwrap_or_default(),
        }));
    }
    ensure!(!receipt.is_empty(), "no upstream Dolt archive pins");
    Ok(serde_json::to_string_pretty(&json!({
        "repository": REPO, "release": tag, "commit": pins.upstream_commit, "archives": receipt,
    }))?)
}

// A previously unknown signature mechanism must get its own verifier before
// a maintainer can use it. Inspect release notes for out-of-band evidence too.
fn looks_signed(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".asc",
        ".sig",
        ".minisig",
        ".pem",
        ".crt",
        ".cert",
        ".bundle",
        "sigstore",
        "provenance",
        "attestation",
        "intoto",
        "cosign",
        "signature",
    ]
    .iter()
    .any(|part| lower.contains(part))
}

async fn verify(
    gh: &impl AsyncFn(&[&str]) -> Result<String>,
    repo: u64,
    name: &str,
    pin: &ManifestAsset,
    commit: &str,
) -> Result<Option<usize>> {
    let endpoint = format!(
        "orgs/dolthub/attestations/sha256:{}?per_page=100",
        pin.archive_sha256
    );
    let listing = match gh(&["api", &endpoint, "--paginate", "--slurp"]).await {
        Err(error) if error.is::<crate::release::provenance::MissingDigestListing>() => {
            return Ok(None);
        }
        result => result?,
    };
    let [page]: [Page; 1] =
        serde_json::from_str(&listing).context("expected one complete public attestation page")?;
    let offered = page
        .attestations
        .iter()
        .filter(|a| a.repository_id == repo)
        .count();
    if offered == 0 {
        return Ok(Some(0));
    }
    // GitHub CLI can succeed if only a subset passed. Require the complete
    // discovery count, including failure for any unsupported predicate.
    let verified: Vec<Value> = serde_json::from_str(
        &gh(&[
            "attestation",
            "verify",
            name,
            "--repo",
            REPO,
            "--source-digest",
            commit,
            "--predicate-type",
            PROVENANCE,
            "--limit",
            "100",
            "--format",
            "json",
        ])
        .await?,
    )?;
    ensure!(
        verified.len() == offered,
        "unverified or changed Dolt attestations"
    );
    for report in verified {
        let statement = &report["verificationResult"]["statement"];
        let subjects = statement["subject"]
            .as_array()
            .context("missing attested archive")?;
        let mut matches = subjects.iter().filter(|s| s["name"] == name);
        ensure!(
            statement["predicateType"] == PROVENANCE
                && matches
                    .next()
                    .is_some_and(|s| s["digest"]["sha256"] == pin.archive_sha256)
                && matches.next().is_none(),
            "verified attestation does not identify this archive"
        );
    }
    Ok(Some(offered))
}

#[cfg(test)]
mod tests;
