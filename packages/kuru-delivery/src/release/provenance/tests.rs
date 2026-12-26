use super::*;
use crate::fixture_engine::engine;
use crate::{archive, fixture_git::FixtureGit, shell_support};
use serde_json::json;

const DISPATCH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BUILDER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const VERSION: Version = Version([1, 2, 3]);

fn receipt(sha: &str) -> Value {
    json!({"repository":REPOSITORY,"commit":BUILDER,"run":"90","attempt":"2","archive_sha256":sha})
}

#[test]
fn engine_search_is_bounded_and_requires_a_unique_full_match() -> Result<()> {
    let mut manifest: Value = serde_json::from_slice(include_bytes!(
        "../../../../kuru-memory/support/dolt-assets.json"
    ))?;
    for asset in manifest["assets"].as_array_mut().unwrap() {
        let payload = engine(asset)?;
        let pin = serde_json::from_value(asset.clone())?;
        let mut decoy = payload.clone();
        decoy[payload.len() / 2] ^= 1;
        assert!(embedded(&decoy, &pin).is_err());
        assert!(embedded(&payload[1..], &pin).is_err());
        assert_eq!(
            embedded(&[&decoy[..], &payload[..], b"trailer"].concat(), &pin)?,
            payload.len() as u64
        );
        assert!(
            embedded(&payload.repeat(2), &pin)
                .unwrap_err()
                .to_string()
                .contains("duplicate")
        );
        assert!(
            embedded(&decoy.repeat(5), &pin)
                .unwrap_err()
                .to_string()
                .contains("too many")
        );
    }
    for invalid in ["", "0", "01", "42\n", "-1"] {
        let mut input = receipt("pin");
        input["run"] = json!(invalid);
        assert!(BuildReceipt::parse(&input.to_string()).is_err());
    }
    Ok(())
}

fn report(kind: &str, subjects: &[Value], predicate: Value) -> Value {
    json!([{"verificationResult":{"statement":{
        "predicateType":kind,"subject":subjects,"predicate":predicate
    }}}])
}

#[tokio::test]
async fn final_candidate_requires_exact_source_and_subjects_in_both_statements() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let dist = root.join("dist");
    let generated = root.join("generated");
    for name in shell_support::NAMES {
        let path = generated.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, format!("fixture {name}"))?;
    }
    fs::create_dir(&dist)?;
    let binary = root.join("fixture");
    let mut manifest: Value = serde_json::from_slice(include_bytes!(
        "../../../../kuru-memory/support/dolt-assets.json"
    ))?;
    let mut origin = Value::Null;
    for pin in manifest["assets"].as_array_mut().unwrap() {
        let bytes = engine(pin)?;
        if pin["provenance"] == "built" {
            origin = receipt(&digest(&bytes));
        }
        let target = pin["target"].as_str().unwrap();
        fs::write(
            &binary,
            [b"fixture ELF".as_slice(), &bytes, b"final signature"].concat(),
        )?;
        kuru_platform::fs::make_executable(&fs::File::open(&binary)?)?;
        archive::package(&binary, target, "1.2.3", &dist)?;
        shell_support::package(&generated, target, "1.2.3", &dist)?;
    }
    let expected = crate::release::assets(&dist, VERSION)?;
    fs::create_dir_all(root.join(MANIFEST).parent().unwrap())?;
    fs::write(root.join(MANIFEST), manifest.to_string())?;
    fs::write(
        root.join("Cargo.toml"),
        "[workspace.package]\nversion='1.2.3'\n",
    )?;
    let git_fixture = FixtureGit::new();
    for args in [
        &["init", "-q"][..],
        &["add", "Cargo.toml", MANIFEST],
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "release",
        ],
    ] {
        assert!(git_fixture.git(root, args).await.status.success());
    }
    let compiled = git(root, &["rev-parse", "HEAD"]).await?;
    // Uncommitted inputs cannot choose a different engine.
    fs::write(root.join(MANIFEST), "{}")?;
    let measure = async |sha: &str, input: &Value| {
        Candidate::measure(root, &dist, VERSION, DISPATCH, sha, &input.to_string()).await
    };
    let candidate = measure(&compiled, &origin).await?;
    assert!(measure(BUILDER, &origin).await.is_err());
    assert!(measure(&compiled, &receipt("wrong")).await.is_err());
    assert_eq!(candidate.subjects, expected);
    assert_eq!(expected.len(), TARGETS.len() * 2 + 1);
    let output = root.join("predicate.json");
    candidate.prepare(&output)?;
    assert!(candidate.prepare(&output).is_err());
    let claim: Value = serde_json::from_slice(&fs::read(output)?)?;
    assert_eq!(claim["compiled_sha"], compiled);
    for (i, t) in TARGETS.iter().enumerate() {
        let actual = &claim["engines"][i];
        let pin = manifest["assets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["target"] == *t)
            .unwrap();
        assert_eq!(actual["target"], *t);
        assert_eq!(actual["archive_sha256"], pin["archive_sha256"]);
        assert_eq!(actual["executable_pin_sha256"], pin["executable_sha256"]);
        if pin["provenance"] == "built" {
            assert_eq!(actual["source"]["receipt"], origin);
        } else {
            assert_eq!(actual["source"], json!({"kind":"upstream-pin"}));
        }
    }
    let subjects: Vec<_> = expected
        .iter()
        .map(|(name, sha)| {
            assert!(!name.ends_with(".sha256"));
            assert_eq!(*sha, digest(&fs::read(dist.join(name)).unwrap()));
            json!({"name":name,"digest":{"sha256":sha}})
        })
        .collect();
    let workflow = json!({"runDetails":{"builder":{"id":format!("https://github.com/{REPOSITORY}/{RELEASE}@{MAIN}")}},"buildDefinition":{
        "buildType":"https://actions.github.io/buildtypes/workflow/v1",
        "externalParameters":{"workflow":{"repository":format!("https://github.com/{REPOSITORY}"),"path":RELEASE,"ref":MAIN}},
        "internalParameters":{"github":{"event_name":"workflow_dispatch","runner_environment":"github-hosted"}},
        "resolvedDependencies":[{"uri":format!("git+https://github.com/{REPOSITORY}@{MAIN}"),"digest":{"gitCommit":DISPATCH}}]
    }});
    let standard = report(SLSA, &subjects, workflow);
    let custom = report(KURU, &subjects, claim);
    let check = |a: &Value, b: &Value| candidate.check(&a.to_string(), &b.to_string());
    check(&standard, &custom)?;

    let proofs = tmp.path().join("proofs");
    for name in ["github", "kuru"] {
        fs::create_dir_all(proofs.join(name))?;
        fs::write(proofs.join(name).join("attestation.json"), b"{}")?;
    }
    let issued = std::cell::Cell::new(0);
    let run = async |args: Vec<OsString>| -> Result<String> {
        let (name, kind, result) = match issued.get() {
            0 => ("github", "https://slsa.dev/provenance/v1", &standard),
            1 => (
                "kuru",
                "https://github.com/replygirl/kuru/attestations/release/v1",
                &custom,
            ),
            _ => anyhow::bail!("unexpected third verification"),
        };
        issued.set(issued.get() + 1);
        assert_eq!(&args[..2], ["attestation", "verify"]);
        assert_eq!(Path::new(&args[2]), dist.join("SHA256SUMS").canonicalize()?);
        assert_eq!(
            &args[3..args.len() - 1],
            [
                "--repo",
                "replygirl/kuru",
                "--signer-workflow",
                "replygirl/kuru/.github/workflows/release.yml",
                "--source-ref",
                "refs/heads/main",
                "--source-digest",
                DISPATCH,
                "--deny-self-hosted-runners",
                "--predicate-type",
                kind,
                "--format=json",
                "--bundle",
            ]
        );
        assert_eq!(
            Path::new(args.last().unwrap()),
            proofs.join(name).join("attestation.json").canonicalize()?
        );
        Ok(result.to_string())
    };
    candidate.verify_with(&proofs, &run).await?;
    assert_eq!(issued.get(), 2);
    let mut forged = standard.clone();
    forged[0]["verificationResult"]["statement"]["predicate"]["runDetails"]["builder"]["id"] =
        json!("other");
    assert!(check(&forged, &custom).is_err());
    let mut ambiguous = standard.clone();
    let sources = ambiguous[0]["verificationResult"]["statement"]["predicate"]["buildDefinition"]["resolvedDependencies"].as_array_mut().unwrap();
    sources.push(sources[0].clone());
    assert!(check(&ambiguous, &custom).is_err());
    for pointer in [
        "/externalParameters/workflow/path",
        "/internalParameters/github/event_name",
        "/internalParameters/github/runner_environment",
        "/resolvedDependencies/0/digest/gitCommit",
    ] {
        let mut altered = standard.clone();
        *altered[0]["verificationResult"]["statement"]["predicate"]["buildDefinition"]
            .pointer_mut(pointer)
            .unwrap() = json!("other");
        assert!(check(&altered, &custom).is_err());
    }
    for pointer in [
        "/predicateType",
        "/subject/0/digest/sha256",
        "/predicate/compiled_sha",
        "/predicate/dispatch_sha",
        "/predicate/engines/0/executable_pin_sha256",
    ] {
        let mut altered = custom.clone();
        *altered[0]["verificationResult"]["statement"]
            .pointer_mut(pointer)
            .unwrap() = json!("other");
        assert!(check(&standard, &altered).is_err());
    }
    let mut duplicate = custom.clone();
    let engines = duplicate[0]["verificationResult"]["statement"]["predicate"]["engines"]
        .as_array_mut()
        .unwrap();
    engines.push(engines[0].clone());
    assert!(check(&standard, &duplicate).is_err());
    let mut omitted = standard.clone();
    let items = omitted[0]["verificationResult"]["statement"]["subject"]
        .as_array_mut()
        .unwrap();
    items.pop();
    assert!(check(&omitted, &custom).is_err());
    let mut duplicate = standard.clone();
    let items = duplicate[0]["verificationResult"]["statement"]["subject"]
        .as_array_mut()
        .unwrap();
    items.push(items[0].clone());
    assert!(check(&duplicate, &custom).is_err());
    let repeated = custom.to_string().replacen(
        "\"archive_bytes\":",
        "\"archive_bytes\":3,\"archive_bytes\":",
        1,
    );
    assert!(candidate.check(&standard.to_string(), &repeated).is_err());
    for name in ["SHA256SUMS", &archive::archive_name("1.2.3", TARGETS[0])?] {
        let path = dist.join(name);
        let mut bytes = fs::read(&path)?;
        bytes[0] ^= 1;
        fs::write(&path, &bytes)?;
        assert!(measure(&compiled, &origin).await.is_err());
        bytes[0] ^= 1;
        fs::write(path, bytes)?;
    }
    Ok(())
}

#[tokio::test]
async fn verifier_requires_a_successful_child_and_keeps_diagnostics_private() -> Result<()> {
    // Listing this harness runs no tests and needs no GitHub credentials.
    let executable = std::env::current_exe()?;
    let listing = github_report(Command::new(&executable).arg("--list")).await?;
    assert!(listing.contains("verifier_requires_a_successful_child"));
    let error = github_report(Command::new(&executable).arg("--unrecognized-private-marker"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("gh failed"));
    assert!(!format!("{error:#}").contains("private-marker"));
    Ok(())
}
