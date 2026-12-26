//! Match the bytes assembled for publication to GitHub's authenticated
//! dispatch and Kuru's separate statement about the actual version checkout.

use super::{
    TARGETS, Version, checked_sha, git, rooted_command, verified_assets_with, workspace_version,
};
use crate::{
    archive::digest,
    bundle::{self, ManifestAsset, Provenance},
    command::{Command, bounded_output},
    published::REPOSITORY,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

const MANIFEST: &str = "packages/kuru-memory/support/dolt-assets.json";
const RELEASE: &str = ".github/workflows/release.yml";
const MAIN: &str = "refs/heads/main";
const SLSA: &str = "https://slsa.dev/provenance/v1";
const KURU: &str = "https://github.com/replygirl/kuru/attestations/release/v1";

/// A missing digest listing is meaningful only when discovering optional
/// upstream evidence. It remains an error for every verification command.
#[derive(Debug)]
pub(crate) struct MissingDigestListing;

impl std::fmt::Display for MissingDigestListing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitHub public attestation listing not found")
    }
}

pub(crate) fn github_text(code: Option<i32>, stdout: Vec<u8>) -> Result<String> {
    // gh api --paginate --slurp wraps the response in a one-element array.
    // Never classify partial pages, malformed errors, or stderr text as absence.
    if code == Some(1)
        && let Ok([error]) = serde_json::from_slice::<[Value; 1]>(&stdout)
        && error
            == serde_json::json!({
                "message": "Not Found",
                "status": "404",
                "documentation_url": "https://docs.github.com/rest/orgs/attestations#list-attestations"
            })
    {
        return Err(anyhow::Error::msg(MissingDigestListing));
    }
    ensure!(code == Some(0), "gh failed ({code:?})");
    Ok(String::from_utf8(stdout)?.trim().to_owned())
}

/// Keep remote metadata and signature reports bounded while reading both
/// pipes. Signed URLs and GitHub diagnostics never enter a published receipt.
pub(crate) async fn github_report(command: &mut Command) -> Result<String> {
    command
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_HOST", "github.com");
    let output = bounded_output(command, Duration::from_secs(180), 4 * 1024 * 1024)
        .await
        .context("read GitHub verification evidence")?;
    github_text(output.status.code(), output.stdout)
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BuildReceipt {
    repository: String,
    commit: String,
    run: String,
    attempt: String,
    archive_sha256: String,
}

impl BuildReceipt {
    fn parse(input: &str) -> Result<Self> {
        ensure!(input.len() <= 1024, "oversized engine build receipt");
        let receipt: Self = serde_json::from_str(input).context("invalid engine build receipt")?;
        checked_sha(&receipt.commit)?;
        ensure!(
            receipt.repository == REPOSITORY,
            "unexpected engine builder repository"
        );
        for id in [&receipt.run, &receipt.attempt] {
            ensure!(
                !id.is_empty()
                    && id.len() <= 19
                    && !id.starts_with('0')
                    && id.bytes().all(|b| b.is_ascii_digit()),
                "invalid engine build run or attempt"
            );
        }
        Ok(receipt)
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Source {
    UpstreamPin,
    KuruBuild {
        recipe: String,
        host: String,
        receipt: BuildReceipt,
    },
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Engine {
    target: String,
    package: String,
    archive_sha256: String,
    archive_bytes: u64,
    executable_pin_sha256: String,
    source: Source,
}

/// Packaging keeps the single include_bytes! stream intact. A header alone
/// proves nothing. Check both ends before hashing the entire pinned extent,
/// with a fixed cost ceiling even for an adversarial sequence of headers.
fn embedded(binary: &[u8], pin: &ManifestAsset) -> Result<u64> {
    let size = pin.compressed_bytes.context("unpinned engine size")?;
    let expanded = u32::try_from(pin.expanded_bytes.context("unpinned engine payload")?)?;
    let width = usize::try_from(size)?;
    ensure!(
        width > 0 && width <= binary.len(),
        "invalid embedded engine size"
    );
    let matches_frame = |bytes: &[u8]| match pin.format.as_str() {
        // Single gzip member, expanded size below 2^32.
        "tar.gz" => bytes.starts_with(b"\x1f\x8b\x08") && bytes.ends_with(&expanded.to_le_bytes()),
        // The strict ZIP codec rejects comments and trailing bytes.
        "zip" => {
            bytes.starts_with(b"PK\x03\x04")
                && bytes.len() >= 22
                && bytes[bytes.len() - 22..].starts_with(b"PK\x05\x06")
                && bytes.ends_with(&[0, 0])
        }
        _ => false,
    };
    let mut found = false;
    for (index, frame) in binary
        .windows(width)
        .filter(|bytes| matches_frame(bytes))
        .enumerate()
    {
        ensure!(index < 4, "too many possible engine frames");
        if digest(frame) == pin.archive_sha256 {
            ensure!(!found, "duplicate embedded engine");
            found = true;
        }
    }
    ensure!(found, "pinned engine archive missing");
    Ok(size)
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    repository: String,
    version: String,
    dispatch_sha: String,
    compiled_sha: String,
    dolt_version: String,
    dolt_commit: String,
    engines: Vec<Engine>,
}

pub struct Candidate {
    claim: Claim,
    subjects: BTreeMap<String, String>,
    manifest: PathBuf,
}

impl Candidate {
    pub async fn measure(
        root: &Path,
        directory: &Path,
        version: Version,
        dispatch: &str,
        compiled: &str,
        origin: &str,
    ) -> Result<Self> {
        checked_sha(dispatch)?;
        checked_sha(compiled)?;
        ensure!(
            git(root, &["rev-parse", "HEAD"]).await? == compiled
                && workspace_version(root, Some(compiled)).await? == version,
            "candidate does not match the version checkout"
        );
        // Read the committed manifest, never a possibly changed working copy.
        let manifest = git(root, &["show", &format!("{compiled}:{MANIFEST}")]).await?;
        Self::from_manifest(
            directory,
            version,
            dispatch,
            compiled,
            origin,
            manifest.as_bytes(),
        )
    }

    fn from_manifest(
        directory: &Path,
        version: Version,
        dispatch: &str,
        compiled: &str,
        origin: &str,
        manifest: &[u8],
    ) -> Result<Self> {
        let pins = bundle::parse_manifest(manifest)?;
        ensure!(
            pins.assets.len() == TARGETS.len(),
            "engine target inventory differs from Release"
        );
        let mut receipt = Some(BuildReceipt::parse(origin)?);
        let mut engines = Vec::with_capacity(TARGETS.len());
        let subjects = verified_assets_with(directory, version, |target, package, executable| {
            let pin = pins.select(target)?;
            let archive_bytes = embedded(executable, pin)
                .with_context(|| format!("check embedded engine in {package}"))?;
            let source = match pin.provenance {
                Provenance::Upstream => Source::UpstreamPin,
                Provenance::Built => {
                    let build = pin.build.as_ref().context("missing engine build recipe")?;
                    let receipt = receipt
                        .take()
                        .context("missing distinct engine build receipt")?;
                    ensure!(
                        receipt.archive_sha256 == pin.archive_sha256,
                        "engine build receipt digest mismatch"
                    );
                    Source::KuruBuild {
                        recipe: build.recipe.clone(),
                        host: build.host.clone(),
                        receipt,
                    }
                }
            };
            engines.push(Engine {
                target: target.into(),
                package: package.into(),
                archive_bytes,
                archive_sha256: pin.archive_sha256.clone(),
                executable_pin_sha256: pin.executable_sha256.clone(),
                source,
            });
            Ok(())
        })?;
        ensure!(receipt.is_none(), "unexpected engine receipt");
        Ok(Self {
            subjects,
            manifest: directory.join("SHA256SUMS").canonicalize()?,
            claim: Claim {
                repository: REPOSITORY.into(),
                version: version.to_string(),
                dispatch_sha: dispatch.into(),
                compiled_sha: compiled.into(),
                dolt_version: pins.version,
                dolt_commit: pins.upstream_commit,
                engines,
            },
        })
    }

    pub fn prepare(&self, output: &Path) -> Result<()> {
        let mut file = fs::File::create_new(output)?;
        serde_json::to_writer(&mut file, &self.claim)?;
        file.write_all(b"\n")?;
        Ok(())
    }

    pub async fn verify(&self, root: &Path, proofs: &Path) -> Result<()> {
        self.verify_with(proofs, &async |args: Vec<OsString>| {
            github_report(rooted_command(root, "gh").args(args)).await
        })
        .await
    }

    async fn verify_with(
        &self,
        proofs: &Path,
        run: &impl AsyncFn(Vec<OsString>) -> Result<String>,
    ) -> Result<()> {
        let verify = async |kind: &str, name: &str| -> Result<String> {
            let path = proofs.join(name).join("attestation.json");
            let info = fs::symlink_metadata(&path)?;
            ensure!(
                info.is_file() && info.len() <= 2 * 1024 * 1024,
                "invalid attestation bundle"
            );
            let mut args = vec![
                "attestation".into(),
                "verify".into(),
                self.manifest.clone().into_os_string(),
            ];
            args.extend(
                [
                    "--repo",
                    REPOSITORY,
                    "--signer-workflow",
                    &format!("{REPOSITORY}/{RELEASE}"),
                    "--source-ref",
                    MAIN,
                    "--source-digest",
                    &self.claim.dispatch_sha,
                    "--deny-self-hosted-runners",
                    "--predicate-type",
                    kind,
                    "--format=json",
                    "--bundle",
                ]
                .map(OsString::from),
            );
            args.push(path.canonicalize()?.into_os_string());
            run(args).await
        };
        // Only a successful GitHub CLI verification reaches the parser.
        // Validate every subject in each signed statement, not just the file
        // whose digest selected the bundle.
        let standard = verify(SLSA, "github")
            .await
            .context("verify GitHub build provenance")?;
        let custom = verify(KURU, "kuru")
            .await
            .context("verify Kuru release attestation")?;
        self.check(&standard, &custom)
    }

    fn check(&self, standard: &str, custom: &str) -> Result<()> {
        let provenance: Value = self.predicate(SLSA, standard)?;
        let definition = &provenance["buildDefinition"];
        let workflow = &definition["externalParameters"]["workflow"];
        let repository = format!("https://github.com/{REPOSITORY}");
        let issuer = &definition["internalParameters"]["github"];
        ensure!(
            definition["buildType"] == "https://actions.github.io/buildtypes/workflow/v1"
                && workflow["repository"] == repository
                && workflow["path"] == RELEASE
                && workflow["ref"] == MAIN
                && issuer["event_name"] == "workflow_dispatch"
                && issuer["runner_environment"] == "github-hosted"
                && provenance["runDetails"]["builder"]["id"]
                    == format!("{repository}/{RELEASE}@{MAIN}")
                && definition["resolvedDependencies"].as_array().is_some_and(
                    |deps| matches!(deps.as_slice(), [source]
                        if source["uri"] == format!("git+{repository}@{MAIN}")
                        && source["digest"]["gitCommit"] == self.claim.dispatch_sha)
                ),
            "provenance does not identify the expected Release dispatch"
        );
        let signed: Claim = self.predicate(KURU, custom)?;
        ensure!(
            signed == self.claim,
            "signed release claim differs from version checkout or measured candidate"
        );
        Ok(())
    }

    fn predicate<T: DeserializeOwned>(&self, kind: &str, report: &str) -> Result<T> {
        let [entry]: [Report<T>; 1] =
            serde_json::from_str(report).context("read verified statement")?;
        let statement = entry.verification_result.statement;
        ensure!(
            statement.predicate_type == kind,
            "unexpected predicate type"
        );
        let mut remaining = self.subjects.clone();
        for subject in statement.subject {
            ensure!(
                remaining.remove(&subject.name).as_ref() == Some(&subject.digest.sha256),
                "unknown, duplicate or incorrect subject"
            );
        }
        ensure!(remaining.is_empty(), "incomplete attested inventory");
        Ok(statement.predicate)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report<T> {
    verification_result: Verification<T>,
}

#[derive(Deserialize)]
struct Verification<T> {
    statement: Statement<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Statement<T> {
    subject: Vec<Subject>,
    predicate_type: String,
    predicate: T,
}

#[derive(Deserialize)]
struct Subject {
    name: String,
    digest: Sha256,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sha256 {
    sha256: String,
}

#[cfg(test)]
mod tests;
