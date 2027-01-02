//! Release trusts the full CI run for its dispatch SHA and refreshes the one
//! input that can change independently of that commit.
use super::{launch_budget, release_repository};
use serde_json::{Value, json};
use std::fs;

fn yaml(path: &str) -> Value {
    let text = fs::read_to_string(release_repository().join(".github").join(path)).unwrap();
    serde_yaml_ng::from_str(&text).unwrap()
}

fn required_steps(job: &Value) -> &[Value] {
    assert!(job.get("continue-on-error").is_none());
    let steps = job["steps"].as_array().unwrap();
    for step in steps {
        assert!(step.get("if").is_none() && step.get("continue-on-error").is_none());
    }
    steps
}

#[test]
fn planning_needs_main_ci_and_fresh_advisories_before_any_version_commit() {
    let release = yaml("workflows/release.yml");
    let jobs = &release["jobs"];
    let sha = "${{ github.sha }}";
    let quality = "./.github/workflows/quality.yml";
    assert_eq!(release["permissions"], json!({"contents":"read"}));
    assert_eq!(release["on"].as_object().unwrap().len(), 1);
    let inputs = &release["on"]["workflow_dispatch"]["inputs"];
    assert_eq!(inputs.as_object().unwrap().len(), 1);
    assert_eq!(inputs["bump"]["default"], "auto");
    assert_eq!(
        release["concurrency"]["group"],
        "${{ github.ref == 'refs/heads/main' && 'release' || github.run_id }}"
    );
    assert_eq!(release["concurrency"]["cancel-in-progress"], false);
    for id in ["source-ci", "advisories", "plan"] {
        assert_eq!(jobs[id]["if"], "github.ref == 'refs/heads/main'");
        let steps = required_steps(&jobs[id]);
        assert!(
            steps[0]["uses"]
                .as_str()
                .unwrap()
                .starts_with("actions/checkout@")
        );
        assert_eq!(steps[0]["with"]["ref"], sha);
        assert_eq!(steps[0]["with"]["persist-credentials"], false);
    }
    for id in ["source-ci", "advisories"] {
        assert!(jobs[id].get("needs").is_none());
        assert_eq!(jobs[id]["steps"].as_array().unwrap().len(), 2);
    }
    assert_eq!(
        jobs["source-ci"]["permissions"],
        json!({"actions":"read","contents":"read"})
    );
    let lookup = &jobs["source-ci"]["steps"][1];
    assert_eq!(lookup["env"], json!({"GH_TOKEN": "${{ github.token }}"}));
    assert_eq!(
        lookup["run"],
        "bash packages/kuru-delivery/support/release-ci.sh"
    );
    assert_eq!(jobs["plan"]["needs"], json!(["source-ci", "advisories"]));
    assert_eq!(jobs["bump"]["needs"], "plan");
    assert_eq!(jobs["verify"]["needs"], "bump");
    assert_eq!(jobs["verify"]["uses"], quality);
    assert_eq!(
        jobs["verify"]["with"]["ref"],
        "${{ needs.bump.outputs.sha }}"
    );
    assert!(jobs.get("source-quality").is_none() && jobs.get("tests").is_none());

    let ci = yaml("workflows/ci.yml");
    assert_eq!(ci["on"]["push"]["branches"], json!(["main"]));
    assert_eq!(ci["jobs"]["quality"]["uses"], quality);
    assert_eq!(ci["jobs"]["quality"]["with"]["ref"], sha);
    assert!(
        ci["jobs"]["ci-gate"]["needs"]
            .as_array()
            .unwrap()
            .contains(&json!("quality"))
    );
}

#[test]
fn both_advisory_jobs_always_refresh_the_database_even_with_a_warm_scanner() {
    let quality = yaml("workflows/quality.yml");
    let release = yaml("workflows/release.yml");
    assert!(
        quality["jobs"]["quality-gate"]["needs"]
            .as_array()
            .unwrap()
            .contains(&json!("advisories"))
    );
    for (workflow, commit) in [
        (&release, "${{ github.sha }}"),
        (&quality, "${{ inputs.ref }}"),
    ] {
        let job = &workflow["jobs"]["advisories"];
        assert_eq!(workflow["permissions"], json!({"contents":"read"}));
        assert!(job.get("permissions").is_none());
        let steps = required_steps(job);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0]["with"]["ref"], commit);
        assert_eq!(steps[1], json!({"uses":"./.github/actions/rustsec"}));
    }
    let action = yaml("actions/rustsec/action.yml");
    assert_eq!(action["runs"]["using"], "composite");
    let steps = required_steps(&action["runs"]);
    assert_eq!(steps.len(), 4);
    let mise = &steps[0];
    let pin = mise["uses"]
        .as_str()
        .unwrap()
        .strip_prefix("jdx/mise-action@")
        .unwrap();
    assert!(pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(mise["with"]["version"], launch_budget::MISE_VERSION);
    assert_eq!(mise["with"]["install_args"], "rust");
    assert_eq!(mise["with"]["cache_save_post"], true);
    assert_eq!(
        mise["with"]["cache_save"],
        "${{ github.ref == 'refs/heads/main' && github.event_name == 'push' }}"
    );
    let key = mise["with"]["cache_key_prefix"].as_str().unwrap();
    assert!(
        key.contains("packages/kuru-delivery/mise.toml")
            && key.contains("packages/kuru-delivery/mise.lock")
    );
    for step in &steps[1..] {
        assert_eq!(step["shell"], "bash");
    }
    assert_eq!(
        steps[1]["run"],
        "mise run //packages/kuru-delivery:setup:advisories"
    );
    assert_eq!(
        steps[2]["env"]["KURU_ADVISORY_DB"],
        "${{ runner.temp }}/kuru-rustsec-advisory-db"
    );
    assert_eq!(
        steps[2]["run"],
        "mise run //packages/kuru-delivery:audit:advisories:refresh\nmise run //packages/kuru-delivery:audit:advisories\n"
    );
    let locks = steps[3]["run"].as_str().unwrap();
    assert!(locks.starts_with("git diff --exit-code -- "));
    for path in [
        "Cargo.lock",
        "mise.lock",
        "apps/kuru-docs/mise.lock",
        "apps/kuru-docs/package-lock.json",
        "packages/kuru-delivery/mise.lock",
        "packages/kuru-delivery/mise.npm.lock",
        "packages/kuru-memory/mise.lock",
    ] {
        assert!(locks.split_whitespace().any(|arg| arg == path), "{path}");
    }
}

#[cfg(unix)]
mod lookup {
    use super::*;
    use crate::{A, B};
    use kuru_delivery::command;
    use tempfile::TempDir;

    // Substitute only gh. Exercise the real shell pipeline, including jq,
    // pagination, the attempt recheck and failure after a partial response.
    const FIXTURE: &str = r#"
gh() {
    case "$*" in
        "api repos/owner/repo/actions/workflows/ci.yml/runs?event=push&branch=main&head_sha=$GITHUB_SHA&per_page=2")
            if [[ -e queried ]]; then
                printf '%s\n' "$RECHECK"
            else
                touch queried
                printf '%s\n' "$RUNS"
            fi ;;
        "api --paginate repos/owner/repo/actions/runs/27/jobs?filter=latest&per_page=100")
            printf '%s\n' "$PAGES"
            return "$API_STATUS" ;;
        *) echo "unexpected request $*" >&2; return 1 ;;
    esac
}
source "$1"
"#;

    async fn check(runs: &Value, pages: &str, recheck: &Value, api_status: &str, expected: bool) {
        let dir = TempDir::new().unwrap();
        let mut bash = command::rooted(dir.path(), "bash");
        bash.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("GITHUB_EVENT_NAME", "workflow_dispatch")
            .env("GITHUB_REF", "refs/heads/main")
            .env("GITHUB_REPOSITORY", "owner/repo")
            .env("GITHUB_SHA", A)
            .env("RUNS", runs.to_string())
            .env("PAGES", pages)
            .env("RECHECK", recheck.to_string())
            .env("API_STATUS", api_status)
            .args(["-c", FIXTURE, "fixture"])
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/support/release-ci.sh"
            ));
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            bash.env("LLVM_PROFILE_FILE", profile);
        }
        let result = command::bounded_output(&mut bash, launch_budget::until_job_deadline(), 8192)
            .await
            .unwrap();
        assert_eq!(
            result.status.success(),
            expected,
            "{runs} {pages} {recheck} {result:?}"
        );
        if expected {
            assert!(String::from_utf8_lossy(&result.stdout).contains("runs/27/attempts/2"));
        } else {
            assert!(
                String::from_utf8_lossy(&result.stderr).contains("::error::"),
                "{result:?}"
            );
        }
    }

    #[tokio::test]
    async fn only_the_exact_successful_main_push_and_its_current_gate_count() {
        let runs = json!({"total_count": 1, "workflow_runs": [{
            "repository":{"full_name":"owner/repo"}, "head_repository":{"full_name":"owner/repo"},
            "id":27, "run_attempt":2, "head_sha":A, "event":"push", "head_branch":"main",
            "path":".github/workflows/ci.yml", "status":"completed", "conclusion":"success"
        }]});
        let gate = json!({"name":"ci-gate","run_id":27,"run_attempt":2,"head_sha":A,
            "status":"completed","conclusion":"success"});
        let pages = |gate: &Value| {
            format!(
                "{}\n{}",
                json!({"total_count":2,"jobs":[{"name":"lint"}]}),
                json!({"total_count":2,"jobs":[gate]})
            )
        };
        let valid = pages(&gate);
        check(&runs, &valid, &runs, "0", true).await;
        check(&runs, &valid, &runs, "1", false).await;
        check(&runs, "{}", &runs, "0", false).await;
        check(&runs, valid.lines().next().unwrap(), &runs, "0", false).await;
        check(
            &runs,
            &json!({"total_count":2,"jobs":[gate,gate]}).to_string(),
            &runs,
            "0",
            false,
        )
        .await;
        for count in [0, 2] {
            let mut other = runs.clone();
            other["total_count"] = json!(count);
            other["workflow_runs"] = json!(vec![&runs["workflow_runs"][0]; count]);
            check(&other, &valid, &runs, "0", false).await;
        }
        for (key, value) in [
            ("event", json!("pull_request")),
            ("event", json!("merge_group")),
            ("event", json!("workflow_dispatch")),
            ("head_branch", json!("feature")),
            ("path", json!(".github/workflows/pull-request.yml")),
            ("head_repository", json!({"full_name":"fork/repo"})),
            ("repository", json!({"full_name":"other/repo"})),
            ("status", json!("in_progress")),
            ("conclusion", json!("failure")),
            ("conclusion", json!("cancelled")),
            ("head_sha", json!(B)),
            ("run_attempt", Value::Null),
        ] {
            let mut other = runs.clone();
            other["workflow_runs"][0][key] = value;
            check(&other, &valid, &runs, "0", false).await;
        }
        for (key, value) in [
            ("name", json!("some-other-gate")),
            ("run_id", json!(28)),
            ("head_sha", json!(B)),
            ("run_attempt", json!(1)),
            ("status", json!("queued")),
            ("conclusion", json!("skipped")),
            ("conclusion", json!("failure")),
            ("conclusion", Value::Null),
        ] {
            let mut other = gate.clone();
            other[key] = value;
            check(&runs, &pages(&other), &runs, "0", false).await;
        }
        let mut rerun = runs.clone();
        rerun["workflow_runs"][0]["run_attempt"] = json!(3);
        check(&runs, &valid, &rerun, "0", false).await;
    }
}
