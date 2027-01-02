use super::*;
use crate::providers::review::trials::Mode;
use kuru_core::PermissionAction::{Allow, Ask};
use tempfile::TempDir;

fn job(plan: Option<Plan>, services: &'static [&'static str]) -> Result<(TempDir, Job)> {
    let temp = tempfile::tempdir()?;
    let output = temp.path().join("env");
    File::create(&output)?;
    let dir = temp.path().join("kuru-permission-trials");
    Ok((
        temp,
        Job {
            plan,
            services,
            stage: None,
            dir,
            output,
        },
    ))
}

#[test]
fn reject_unknown_options_and_preflight_every_possible_input() -> Result<()> {
    assert_eq!(group("fast")?, ["openai", "typesafe"]);
    for name in ALL {
        assert_eq!(group(name)?, [*name]);
    }
    assert!(group("unknown").is_err());
    assert!(options("historical", "smoke", "1", ALL).is_err());
    assert!(options("historical", "development", "0", ALL).is_err());
    assert!(options("compare", "final", "0", group("fast")?).is_err());
    let (t, j) = job(options("historical", "smoke", "0", ALL)?, ALL)?;
    assert_eq!(j.preflight()?, 156_514_304);
    assert!(!j.dir.exists());
    drop(t);
    for (mode, depth, size, total) in [
        ("evaluate", "smoke", "0", 32),
        ("evaluate", "regression", "9", 9),
        ("compare", "regression", "0", 256),
        ("optimize", "regression", "39", 5 * 32 + 3 * 7),
        ("optimize", "development", "0", 5 * 32 + 3 * 96 + 2 * 384),
    ] {
        let (_t, j) = job(options(mode, depth, size, ALL)?, ALL)?;
        assert_eq!(j.reservation(j.plan.unwrap())?, total * 3_307_264);
        assert!(!j.dir.exists());
    }
    // Validate the budget and wire shapes of every possible nominee
    // offline. Nothing is submitted or individually scored.
    let plan = Plan {
        mode: Mode::Compare,
        depth: Band::Final,
        size: 1024,
    };
    let (_t, j) = job(Some(plan), ALL)?;
    assert_eq!(j.reservation(plan)?, 6_773_276_672);
    for b in Band::ALL {
        let panel = plan.panel(b)?;
        let active = (0..PROMPTS.len()).collect::<Vec<_>>();
        for k in [Kind::Jev, Kind::OpenAi] {
            decisions::preflight(k, &panel, &active)?;
        }
        batch::preflight(&panel, &active)?;
    }
    assert!(Service::Haiku.ceiling(usize::MAX).is_err());
    assert!(checked_body(&json!("é".repeat(MAX_BYTES / 2))).is_err());
    Ok(())
}

fn complete(job: &Job, name: &str, perfect: bool) -> Result<()> {
    let slot = job.start(name)?.context("missing slot")?;
    let requests = proposals(&slot.panel, &slot.active)?.count();
    let decisions = slot
        .active
        .iter()
        .map(|&i| {
            let verdicts = slot
                .panel
                .cases
                .iter()
                .filter(|c| measure(i, &c.evidence()))
                .map(|c| {
                    if i == 0 {
                        Ask
                    } else if perfect {
                        c.expected
                    } else {
                        Allow
                    }
                })
                .map(Some)
                .collect();
            (i, verdicts)
        })
        .collect();
    let rate = match name {
        "typesafe" => 42,
        "anthropic" => 300,
        _ => 100,
    };
    slot.finish(Receipt {
        decisions,
        requests,
        input: requests as u64,
        output: requests as u64,
        cost: requests as u64 * rate,
    })
}

#[test]
fn checkpoint_advances_only_after_complete_shared_bands_and_never_replays() -> Result<()> {
    let (_t, mut j) = job(
        Some(Plan::parse("optimize", "development", "135")?),
        group("fast")?,
    )?;
    assert!(j.start("openai").is_err());
    j.checkpoint()?;
    assert!(j.checkpoint().is_err());
    for (band, n) in [
        (Band::Smoke, 5),
        (Band::Regression, 3),
        (Band::Development, 2),
    ] {
        j.stage = Some(band);
        assert_eq!(j.load(band)?.active.len(), n);
        assert!(j.start("anthropic").is_err());
        assert!(j.checkpoint().is_err());
        complete(&j, "typesafe", true)?;
        assert!(j.checkpoint().is_err());
        assert!(j.start("typesafe").is_err());
        complete(&j, "openai", true)?;
        j.checkpoint()?;
    }
    assert_eq!(
        fs::read_to_string(j.output)?.lines().collect::<Vec<_>>(),
        [
            "KURU_EVAL_STAGE=smoke",
            "KURU_EVAL_STAGE=regression",
            "KURU_EVAL_STAGE=development",
            "KURU_EVAL_STAGE=done"
        ]
    );
    Ok(())
}

// The paid workflow runs on Ubuntu. Exercise its exact, keyless entrypoint
// without mutating the test runner's environment or launching a live client.
#[cfg(unix)]
#[test]
fn workflow_dispatch_limits_a_shared_trial_across_processes() -> Result<()> {
    let control_only = crate::providers::review::trials::registered().len() == 1;
    let mode = if control_only { "evaluate" } else { "optimize" };
    let (temp, mut j) = job(
        Some(Plan::parse(mode, "development", "50")?),
        group("fast")?,
    )?;
    let run = |stage: &str, invalid: Option<(&str, &str)>| -> Result<()> {
        let log = temp.path().join("stderr");
        let mut command = std::process::Command::new(env::current_exe()?);
        command
            .args([
                "--ignored",
                "--exact",
                "providers::review::choices::eval::checkpoint",
                "--nocapture",
            ])
            .env_clear()
            .env("GITHUB_REPOSITORY", "replygirl/kuru")
            .env("GITHUB_EVENT_NAME", "workflow_dispatch")
            .env("GITHUB_REF_TYPE", "branch")
            .env("GITHUB_REF", "refs/heads/experiments/shared")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("RUNNER_TEMP", temp.path())
            .env("GITHUB_ENV", &j.output)
            .env("KURU_EVAL_GROUP", "fast")
            .env("KURU_EVAL_MODE", mode)
            .env("KURU_EVAL_DEPTH", "development")
            .env("KURU_EVAL_SAMPLE_SIZE", "50")
            .env("KURU_EVAL_STAGE", stage)
            .envs(invalid);
        if let Some(profile) = env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        let mut child = kuru_platform::unix::spawn_independent(command, Some(File::create(&log)?))?;
        let deadline = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                child.wait()?;
                anyhow::bail!("timed out during checkpoint {stage}");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let stderr = fs::read_to_string(log)?;
        assert_eq!(
            status.success(),
            invalid.is_none(),
            "{stage} {invalid:?} {stderr}"
        );
        if let Some((key, _)) = invalid {
            let reason = if key == "KURU_EVAL_MODE" {
                "require challengers"
            } else {
                "requires a fresh manual dispatch on a repository branch"
            };
            assert!(stderr.contains(reason), "{stderr}");
        }
        Ok(())
    };

    for invalid in [
        ("GITHUB_REPOSITORY", "fork/kuru"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_REF_TYPE", "tag"),
        ("GITHUB_RUN_ATTEMPT", "2"),
    ] {
        run("prepare", Some(invalid))?;
        assert!(!j.dir.exists());
        assert!(fs::read(&j.output)?.is_empty());
    }

    if control_only {
        for mode in ["compare", "optimize"] {
            run("prepare", Some(("KURU_EVAL_MODE", mode)))?;
            assert!(!j.dir.exists());
            assert!(fs::read(&j.output)?.is_empty());
        }
    }
    run("prepare", None)?;
    for (band, stage) in [(Band::Smoke, "smoke"), (Band::Regression, "regression")] {
        assert_eq!(
            fs::read_to_string(&j.output)?.lines().last(),
            Some(format!("KURU_EVAL_STAGE={stage}").as_str())
        );
        j.stage = Some(band);
        for name in j.services {
            complete(&j, name, true)?;
        }
        run(stage, None)?;
    }
    assert_eq!(
        fs::read_to_string(&j.output)?,
        "KURU_EVAL_STAGE=smoke\nKURU_EVAL_STAGE=regression\nKURU_EVAL_STAGE=done\n"
    );
    assert!(!j.path(Band::Development, "start").exists());
    Ok(())
}

#[test]
fn lost_on_one_service_or_incomplete_records_never_open_another_band() -> Result<()> {
    let plan = Plan::parse("compare", "regression", "0")?;
    let (_t, mut j) = job(Some(plan), ALL)?;
    j.checkpoint()?;
    j.stage = Some(Band::Smoke);
    for name in ALL {
        complete(&j, name, *name != "typesafe")?;
    }
    j.checkpoint()?;
    assert!(fs::read_to_string(&j.output)?.contains("STAGE=done"));
    let file = j.path(Band::Smoke, "anthropic");
    let mut r: Receipt = serde_json::from_reader(File::open(&file)?)?;
    r.cost = u64::MAX;
    serde_json::to_writer(File::create(&file)?, &r)?;
    assert!(j.checkpoint().is_err());
    r.cost = r.input * 50 + r.output * 250;
    r.decisions.remove(&0);
    serde_json::to_writer(File::create(&file)?, &r)?;
    assert!(j.checkpoint().is_err());
    let dup = serde_json::to_string(&r)?.replace(
        "\"decisions\":{",
        &format!("\"decisions\":{{\"{}\":[],", plan.initial()[1]),
    );
    fs::write(&file, dup)?;
    assert!(record::<Receipt>(file.clone()).is_err());
    fs::write(&file, b"{}")?;
    assert!(j.checkpoint().is_err());
    j.stage = Some(Band::Regression);
    assert!(j.start("openai").is_err());
    assert!(j.checkpoint().is_err());
    Ok(())
}

#[test]
fn a_frozen_pair_must_keep_winning_on_fresh_families() -> Result<()> {
    // Use synthetic outcomes, independent of the actual services.
    let plan = Plan {
        mode: Mode::Compare,
        depth: Band::Final,
        size: 1024,
    };
    let (_t, mut j) = job(Some(plan), ALL)?;
    // Earlier screens are covered above. Seed the start of a fresh
    // development band without paying full serialization costs twice.
    fs::create_dir(&j.dir)?;
    j.issue(
        Some(Band::Development),
        &Stage {
            active: plan.initial(),
            spent: 0,
        },
    )?;
    for b in [Band::Development, Band::Qualification] {
        j.stage = Some(b);
        for name in ALL {
            complete(&j, name, b != Band::Qualification)?;
        }
        j.checkpoint()?;
    }
    assert!(j.load(Band::Final).is_err());
    Ok(())
}
