use super::*;
use crate::release::provenance::github_text;

const NO_LISTING: &str = r#"[{"message":"Not Found","documentation_url":"https://docs.github.com/rest/orgs/attestations#list-attestations","status":"404"}]"#;
use crate::{bundle::parse_manifest, fixture_engine::engine};
use anyhow::bail;
use std::{cell::Cell, fs};
use tempfile::TempDir;

struct Fixture {
    pins: Manifest,
    assets: Vec<Value>,
    archives: Directory,
    _dir: TempDir,
}

impl Fixture {
    fn new() -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let mut candidate: Value = serde_json::from_slice(include_bytes!(
            "../../../kuru-memory/support/dolt-assets.json"
        ))?;
        let mut assets = Vec::new();
        for pin in candidate["assets"].as_array_mut().unwrap() {
            // All targets share the exact LICENSES pin, including the build
            // that has no upstream release attachment to fetch or query.
            let archive = engine(pin)?;
            if pin["provenance"] != "upstream" {
                continue;
            }
            let name = format!(
                "{}.{}",
                pin["stem"].as_str().unwrap(),
                pin["format"].as_str().unwrap()
            );
            fs::write(dir.path().join(&name), &archive)?;
            assets.push(json!({
                "name":name,
                "browser_download_url":pin["url"],
                "size":archive.len(),
                "digest":format!("sha256:{}", pin["archive_sha256"].as_str().unwrap()),
            }));
        }
        Ok(Self {
            archives: Directory::open(
                &dir.path().canonicalize()?,
                Privacy::Inherited,
                NameRetention::Pinned,
            )?,
            pins: parse_manifest(&serde_json::to_vec(&candidate)?)?,
            assets,
            _dir: dir,
        })
    }

    async fn probe(&self, failure: &str) -> Result<Value> {
        let tag = format!("v{}", self.pins.version);
        let first = &self.assets[0];
        let signed_digest = first["digest"].as_str().unwrap();
        let verified = Cell::new(0);
        let queries = Cell::new(0);
        let command = async |args: &[&str]| -> Result<String> {
            let response = match args {
                ["api", "repos/dolthub/dolt", "--jq", ".id"] if failure == "missing-repo" => {
                    return github_text(Some(1), NO_LISTING.as_bytes().to_vec());
                }
                ["api", "repos/dolthub/dolt", "--jq", ".id"] => json!(42),
                ["api", path, "--jq", ".sha"] => {
                    assert_eq!(*path, format!("repos/dolthub/dolt/commits/{tag}"));
                    return Ok(if failure == "commit" {
                        "wrong".into()
                    } else {
                        self.pins.upstream_commit.clone()
                    });
                }
                ["api", path] => {
                    assert_eq!(*path, format!("repos/dolthub/dolt/releases/tags/{tag}"));
                    json!({"id":7, "tag_name":if failure=="tag" {"v0"} else {&tag}, "draft":false, "prerelease":false})
                }
                [
                    "api",
                    "repos/dolthub/dolt/releases/7/assets?per_page=100",
                    "--paginate",
                    "--slurp",
                ] => {
                    let mut assets = self.assets.clone();
                    match failure {
                        "size" => assets[0]["size"] = json!(1),
                        "digest" => assets[0]["digest"] = json!("sha256:wrong"),
                        "url" => assets[0]["browser_download_url"] = json!("https://other.invalid"),
                        "missing" => {
                            assets.remove(0);
                        }
                        "duplicate" => assets.push(first.clone()),
                        "signature" => {
                            let mut signature = first.clone();
                            signature["name"] = json!("SHA256SUMS.asc");
                            assets.push(signature);
                        }
                        _ => (),
                    }
                    json!([assets])
                }
                ["api", path, "--paginate", "--slurp"] => {
                    queries.set(queries.get() + 1);
                    let digest = path
                        .strip_prefix("orgs/dolthub/attestations/")
                        .unwrap()
                        .strip_suffix("?per_page=100")
                        .unwrap();
                    assert!(self.assets.iter().any(|asset| asset["digest"] == digest));
                    if digest != signed_digest {
                        // Another Dolt repository cannot endorse these upstream pins.
                        if failure == "missing-listing" {
                            return github_text(Some(1), NO_LISTING.as_bytes().to_vec());
                        }
                        if failure == "other-failure" {
                            return github_text(
                                Some(1),
                                NO_LISTING.replace("404", "403").into_bytes(),
                            );
                        }
                        if failure == "late-denial" {
                            bail!("unavailable");
                        }
                        if failure == "empty" {
                            json!([{"attestations":[]}])
                        } else {
                            json!([{"attestations":[{"repository_id":90}]}])
                        }
                    } else {
                        match failure {
                            "malformed" => json!([{}]),
                            "pagination" => json!([{"attestations":[]},{"attestations":[]}]),
                            "unverified" => {
                                json!([{"attestations":[{"repository_id":42},{"repository_id":42}]}])
                            }
                            _ => json!([{"attestations":[{"repository_id":42}]}]),
                        }
                    }
                }
                [
                    "attestation",
                    "verify",
                    name,
                    "--repo",
                    "dolthub/dolt",
                    "--source-digest",
                    sha,
                    "--predicate-type",
                    "https://slsa.dev/provenance/v1",
                    "--limit",
                    "100",
                    "--format",
                    "json",
                ] => {
                    assert_eq!(*name, first["name"]);
                    assert_eq!(*sha, self.pins.upstream_commit);
                    verified.set(verified.get() + 1);
                    if failure == "missing-verification" {
                        return github_text(Some(1), NO_LISTING.as_bytes().to_vec());
                    }
                    if failure == "invalid" {
                        bail!("signature verification failed");
                    }
                    let mut subject = json!({"name":name,"digest":{"sha256":&signed_digest[7..]}});
                    match failure {
                        "subject" => subject["name"] = json!("unrelated"),
                        "bytes" => subject["digest"]["sha256"] = json!("wrong"),
                        _ => (),
                    }
                    json!([{"verificationResult":{"statement":{"predicateType":PROVENANCE,"subject":[subject]}}}])
                }
                _ => bail!("unexpected command {args:?}"),
            };
            Ok(response.to_string())
        };
        let receipt = inspect(&self.archives, &self.pins, &command).await?;
        assert_eq!(queries.get(), self.assets.len());
        assert_eq!(verified.get(), 1);
        Ok(serde_json::from_str(&receipt)?)
    }
}

#[tokio::test]
async fn check_real_archives_and_report_evidence_only_for_upstream_files() -> Result<()> {
    let fixture = Fixture::new()?;
    let receipt = fixture.probe("").await?;
    assert_eq!(receipt["commit"], fixture.pins.upstream_commit);
    let archives = receipt["archives"].as_array().unwrap();
    assert_eq!(archives.len(), fixture.assets.len());
    assert!(archives.len() < fixture.pins.assets.len());
    for (index, entry) in archives.iter().enumerate() {
        let published = &fixture.assets[index];
        assert_eq!(entry["archive"], published["name"]);
        assert_eq!(entry["sha256"], &published["digest"].as_str().unwrap()[7..]);
        assert_eq!(
            entry["evidence"],
            if index == 0 { "verified" } else { "none-found" }
        );
        assert_eq!(entry["verified_attestations"], usize::from(index == 0));
    }
    Ok(())
}

#[tokio::test]
async fn missing_public_digest_listing_is_distinct_from_a_successful_empty_page() -> Result<()> {
    let fixture = Fixture::new()?;
    for (mode, reason) in [
        ("empty", "none-found"),
        ("missing-listing", "no-public-listing"),
    ] {
        let receipt = fixture.probe(mode).await?;
        let entries = receipt["archives"].as_array().unwrap();
        assert!(entries.len() > 1);
        assert_eq!(entries[0]["evidence"], "verified");
        for entry in &entries[1..] {
            assert_eq!(entry["evidence"], reason);
            assert_eq!(entry["verified_attestations"], 0);
        }
    }
    Ok(())
}

#[test]
fn arbitrary_github_errors_do_not_count_as_missing_digest_listings() {
    use crate::release::provenance::MissingDigestListing;
    for body in ["401", "403", "429", "500", "502"]
        .map(|code| NO_LISTING.replace("404", code))
        .into_iter()
        .chain([
            NO_LISTING.replace("list-attestations", "another-endpoint"),
            NO_LISTING.replace("[{", "[{}, {"),
            "404 Not Found private-marker".into(),
        ])
    {
        let error = github_text(Some(1), body.into_bytes()).unwrap_err();
        assert!(
            !error.is::<MissingDigestListing>() && !format!("{error:#}").contains("private-marker")
        );
    }
}

#[tokio::test]
async fn never_issue_a_partial_or_unconfirmed_receipt() -> Result<()> {
    let fixture = Fixture::new()?;
    for failure in [
        "missing-repo",
        "missing-verification",
        "other-failure",
        "tag",
        "commit",
        "size",
        "digest",
        "url",
        "missing",
        "duplicate",
        "signature",
        "malformed",
        "pagination",
        "unverified",
        "invalid",
        "subject",
        "bytes",
        "late-denial",
    ] {
        assert!(fixture.probe(failure).await.is_err(), "{failure}");
    }
    let archive = fixture
        .archives
        .path()
        .join(fixture.assets[0]["name"].as_str().unwrap());
    let mut changed = fs::read(&archive)?;
    changed[0] ^= 1;
    fs::write(archive, &changed)?;
    assert!(
        fixture
            .probe("")
            .await
            .unwrap_err()
            .to_string()
            .contains("checksum mismatch")
    );
    Ok(())
}
