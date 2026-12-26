#![cfg(feature = "tooling")]

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

const RELEASE: &str = include_str!("../../../.github/workflows/release.yml");
const BUNDLE: &str = include_str!("../../../.github/workflows/bundle-build.yml");
const INVENTORY: &str = "dist/*.tar.gz\ndist/*.zip\ndist/SHA256SUMS\n";
const PREDICATE: &str = "https://github.com/replygirl/kuru/attestations/release/v1";

fn actions(job: &Value, order: &[&str]) -> Result<()> {
    let steps = job["steps"].as_array().context("missing steps")?;
    ensure!(steps.len() == order.len() && job["runs-on"] == "ubuntu-latest");
    for (step, expected) in steps.iter().zip(order) {
        ensure!(step["if"].is_null() && step["continue-on-error"].is_null());
        if *expected == "run" {
            ensure!(step["uses"].is_null() && step["run"].is_string());
            continue;
        }
        let (name, pin) = step["uses"]
            .as_str()
            .and_then(|s| s.split_once('@'))
            .context("missing pinned action")?;
        ensure!(
            step["run"].is_null()
                && name == *expected
                && pin.len() == 40
                && pin.bytes().all(|b| b.is_ascii_hexdigit()),
            "wrong or unpinned {expected}"
        );
    }
    Ok(())
}

fn contract(source: &str) -> Result<()> {
    let wf: Value = serde_yaml_ng::from_str(source)?;
    ensure!(wf["permissions"] == json!({"contents":"read"}));
    let jobs = wf["jobs"].as_object().context("release jobs")?;
    for (name, job) in jobs {
        if name == "attest-candidate" {
            continue;
        }
        ensure!(
            job["permissions"] != "write-all" && job["permissions"]["attestations"] != "write",
            "unexpected signing permission in {name}"
        );
        for step in job["steps"].as_array().into_iter().flatten() {
            ensure!(
                !step["uses"]
                    .as_str()
                    .is_some_and(|uses| uses.starts_with("actions/attest")),
                "unexpected signer in {name}"
            );
        }
    }
    let signer = &jobs["attest-candidate"];
    ensure!(signer["needs"] == "assemble-candidate");
    ensure!(
        signer["permissions"]
            == json!({"contents":"read","id-token":"write","attestations":"write"})
    );
    let download = "actions/download-artifact";
    let upload = "actions/upload-artifact";
    actions(
        signer,
        &[download, "actions/attest", "actions/attest", upload, upload],
    )?;
    let steps = &signer["steps"];
    ensure!(steps[0]["with"]["name"] == "${{ needs.assemble-candidate.outputs.artifact_name }}");
    let mut inputs = json!({"subject-path":INVENTORY,"create-storage-record":false});
    ensure!(steps[1]["with"] == inputs);
    inputs["predicate-type"] = json!(PREDICATE);
    inputs["predicate-path"] = json!("release-predicate.json");
    ensure!(steps[2]["with"] == inputs);

    let verify = &jobs["verify-provenance"];
    ensure!(
        verify["permissions"] == json!({"contents":"read"})
            && verify["needs"]
                .as_array()
                .context("verifier dependencies")?
                .contains(&json!("attest-candidate"))
    );
    actions(
        verify,
        &[
            "actions/checkout",
            "jdx/mise-action",
            download,
            download,
            download,
            "run",
        ],
    )?;
    let checks = &verify["steps"];
    ensure!(checks[0]["with"]["ref"] == "${{ needs.bump.outputs.sha }}");
    ensure!(checks[2]["with"]["name"] == steps[0]["with"]["name"]);
    for (index, kind) in [(3, "github"), (4, "kuru")] {
        ensure!(steps[index - 2]["id"] == format!("{kind}-proof"));
        ensure!(
            steps[index]["with"]["path"]
                == format!("${{{{ steps.{kind}-proof.outputs.bundle-path }}}}")
        );
        ensure!(steps[index]["with"]["if-no-files-found"] == "error");
        ensure!(
            checks[index]["with"]["artifact-ids"]
                == format!("${{{{ needs.attest-candidate.outputs.{kind}_bundle }}}}")
        );
        ensure!(checks[index]["with"]["path"] == format!("proofs/{kind}"));
    }
    for (name, operation) in [
        ("assemble-candidate", "prepare release-predicate.json"),
        ("verify-provenance", "verify proofs"),
    ] {
        let step = jobs[name]["steps"]
            .as_array()
            .context("measurement steps")?
            .iter()
            .find(|s| {
                s["run"]
                    .as_str()
                    .is_some_and(|r| r.contains("release:tool -- provenance"))
            })
            .context("missing measurement")?;
        let run = step["run"].as_str().context("measurement command")?;
        ensure!(run.trim_end().ends_with(operation) && run.contains("--dispatch \"$GITHUB_SHA\" --sha \"$COMPILED_SHA\" --engine-origin \"$ENGINE_ORIGIN\""));
        ensure!(
            step["env"]["COMPILED_SHA"] == "${{ needs.bump.outputs.sha }}"
                && step["env"]["ENGINE_ORIGIN"] == "${{ needs.dolt-windows-arm64.outputs.origin }}"
        );
    }
    ensure!(
        jobs["verify-staged"]["needs"]
            .as_array()
            .context("staging dependencies")?
            .contains(&json!("verify-provenance"))
    );
    Ok(())
}

#[test]
fn signing_is_isolated_and_cannot_be_skipped_or_reordered() -> Result<()> {
    contract(RELEASE)?;
    for (from, to) in [
        ("needs: assemble-candidate", "needs: build"),
        ("actions/attest@", "actions/unrelated@"),
        ("actions/attest@", "actions/attest@v4#"),
        (
            "create-storage-record: false",
            "create-storage-record: true",
        ),
        (
            "dist/SHA256SUMS\n          create-storage-record",
            "dist/*.sha256\n          create-storage-record",
        ),
        ("--dispatch \"$GITHUB_SHA\"", "--dispatch \"$COMPILED_SHA\""),
        ("      attestations: write", "      attestations: read"),
        (
            "      actions: read",
            "      actions: read\n      attestations: write",
        ),
        ("verify proofs", "prepare proofs"),
        (", verify-provenance]", "]"),
    ] {
        let changed = RELEASE.replacen(from, to, 1);
        assert_ne!(RELEASE, changed, "stale mutation {from}");
        assert!(contract(&changed).is_err(), "accepted {from} -> {to}");
    }
    Ok(())
}

#[test]
fn engine_origin_is_written_once_after_the_build_and_cannot_be_reattributed_on_hit() {
    let wf: Value = serde_yaml_ng::from_str(BUNDLE).unwrap();
    let job = &wf["jobs"]["windows-arm64-input"];
    assert_eq!(
        job["outputs"]["origin"],
        "${{ steps.input.outputs.origin }}"
    );
    assert_eq!(
        wf["on"]["workflow_call"]["outputs"]["origin"]["value"],
        "${{ jobs.windows-arm64-input.outputs.origin }}"
    );
    let steps = job["steps"].as_array().unwrap();
    let step = |name: &str| steps.iter().find(|s| s["name"] == name).unwrap();
    let compile = step("Verify built bytes against the pin");
    assert_eq!(compile["if"], "steps.restored.outputs.verified != 'true'");
    let run = compile["run"].as_str().unwrap();
    assert!(run.find("exit 1").unwrap() < run.find("git rev-parse HEAD").unwrap());
    for key in [
        "$GITHUB_RUN_ID",
        "$GITHUB_RUN_ATTEMPT",
        "$GITHUB_REPOSITORY",
        "$observed",
        "/origin.json",
    ] {
        assert!(run.contains(key), "{key}");
    }
    assert_eq!(BUNDLE.matches("$GITHUB_RUN_ID").count(), 1);
    let restore = step("Verify restored bytes against the pin")["run"]
        .as_str()
        .unwrap();
    for check in [
        "$PINNED_SHA256",
        "$PINNED_BYTES",
        ".repository == $repo",
        ".archive_sha256 == $sha",
        ".commit",
        ".run,.attempt",
        "/origin.json",
    ] {
        assert!(restore.find(check).unwrap() < restore.find("verified=true").unwrap());
    }
    assert!(
        step("Select the input artifact")["run"]
            .as_str()
            .unwrap()
            .contains("origin.json")
    );
}
