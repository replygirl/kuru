//! Derivation record for the delivery fixtures' launch bounds.
//!
//! Every bounded launch here already ends on its own event:
//! `command::output` and `command::bounded_output` return once the command has
//! exited and both pipes reached EOF, and the native bootstrap acknowledgment
//! wait returns at its newline. A bound only decides when a launch that has
//! not reached its event is reported as stalled, so each one is taken from the
//! budget that governs the launch, never chosen for runner speed:
//!
//! - Coverage-dispatched launches with no product or vendor budget of their own
//!   (`powershell_diagnostics.rs` wrapper launches: mise, `cmd.exe` and
//!   PowerShell 7 startup; `bootstrap_windows.rs`: stock PowerShell startup and
//!   `Add-Type` compilation, around `install.ps1`'s own 60 s stream, download
//!   and DEFLATE deadlines and its 30 s recovery wait, which end the script
//!   through its exit) wait for their event until [`until_job_deadline`].
//! - The previous release's updater (`previous_updater.rs`, also the candidate
//!   support generator in `previous_release_update.rs`) runs in the `install`
//!   and `verify-staged` jobs, which record no job start, so it takes the
//!   Windows updating parent's serial waits on its trusted helper,
//!   [`update_handoff`], composed from the product's
//!   `kuru_delivery::update_budget` constants.
//! - Native mise launches (`mise_acceptance.rs`) take mise's stalled-request
//!   budget, [`mise_stalled_request`], plus the memory package's backstop for
//!   one Kuru lifecycle that creates its store.
//! - The other delivery fixture launches also wait for their event until
//!   [`until_job_deadline`]: the shell bootstrap under its stub `curl`
//!   (`bootstrap_install.rs`; the stub ignores the script's `--max-time`, so no
//!   product budget runs on that path), the advisory scanner CLI and its
//!   fixture binary (`advisory.rs`), each fixture Git call (`fixture_git.rs`),
//!   the bundle-prepare CLI (`bundle_prepare.rs`), Communique-backed release
//!   notes (`release_notes.rs`) and the re-executed foreign-repository test
//!   (`repository_environment.rs`). The product budgets these launches can
//!   reach are private to the delivery library: the advisory Git bound (60 s)
//!   and scan bound (180 s), the bundle cache lock (180 s) and download
//!   (120 s), the Communique run (600 s) and each release Git or `cog` step
//!   (180 s). None of them can be named here without exposing product code,
//!   and the job deadline is longer than every one of them, so a launch that
//!   reaches one of those bounds reports the product's own error first.
//! - The native Windows update fixtures (`windows_update.rs`) drive the
//!   trusted helper's handoff, so they take [`update_handoff`].
//! - Where the bound is the stimulus (a test that requires the product's
//!   timeout path to fire), it is [`CHILD_START_ALLOWANCE`]: the timeout only
//!   needs to follow the fixture's start, and a longer one costs only time.
//!
//! Trade at the job deadline: a launch bounded by [`until_job_deadline`] that
//! stalls ends at the same deadline the coverage orchestrator enforces on the
//! test process. Both convert it from whole seconds against the truncated
//! current second, each ending up to a second after it, so which fires first
//! is not determined, and the launch's own stall diagnostics are not assured.
//! When the orchestrator fires first it terminates the test process tree; its
//! stall report names the unfinished test and carries that test's output so
//! far, but its process sample covers only the test process root (Unix root
//! state, Windows CPU times and working set), not the wrapper subtree that
//! `bounded_output` would have described. The stall also takes the partition's
//! remaining time, so that attempt leaves the rest of the binary's tests
//! unrun. Both follow from having no launch budget to take a shorter bound
//! from; a recorded wrapper budget would replace them.
//!
//! Follow-on: the `install` and `verify-staged` jobs, and the release
//! workflow's ordinary `tests` job, record no job start. Recording
//! `KURU_COVERAGE_JOB_STARTED` and `KURU_COVERAGE_JOB_MINUTES` on the steps
//! that run these binaries would let the previous updater's launches with no
//! product budget (`--version`, completions, man-page generation and the Unix
//! update) and the release job's wrapper launches take [`until_job_deadline`]
//! instead of the handoff budget or the local window.

#![allow(dead_code)] // Each includer uses a subset.

use kuru_delivery::update_budget::{CLEANUP, PUBLICATION, STARTUP};
use std::{sync::LazyLock, time::Duration};

/// Allowance for a fixture child to start (exec, its runtime, its first
/// marker) before a bound that must fire after that start, stated as the
/// memory package's `CHILD_START_MARGIN` is. It is used only where the bound
/// is the stimulus: the product's timeout path is what the test requires, so
/// every run waits it out, and a longer allowance costs time, never a result.
pub const CHILD_START_ALLOWANCE: Duration = Duration::from_secs(5);

/// The previous Windows updater's serial waits on its trusted helper,
/// paired with the corresponding wait sites in update.rs and update_channel.rs.
/// Historical executables have one fixed publication interval. The current
/// updater renews that interval on completed work. Tests still use the sum
/// as an independent backstop for their fixed local fixtures.
pub const UPDATE_HANDOFF_WAITS: [(&str, Duration); 7] = [
    ("listener.accept(&child,STARTUP)", STARTUP),
    (
        "tokio::time::timeout(STARTUP,async{pipe.write_all(",
        STARTUP,
    ),
    (
        "receive_publication(&mutpipe,PUBLICATION,STARTUP)",
        PUBLICATION,
    ),
    ("pipe.close(STARTUP).await?;", STARTUP),
    (
        "Err((error,child.wait(STARTUP+CLEANUP).await))",
        STARTUP.saturating_add(CLEANUP),
    ),
    ("tokio::time::timeout(CLEANUP,&muttask)", CLEANUP),
    ("letclosed=pipe.close(CLEANUP).await;", CLEANUP),
];

/// Test backstop derived from the original serial handoff waits.
pub const fn update_handoff() -> Duration {
    let mut total = Duration::ZERO;
    let mut index = 0;
    while index < UPDATE_HANDOFF_WAITS.len() {
        total = total.saturating_add(UPDATE_HANDOFF_WAITS[index].1);
        index += 1;
    }
    total
}

/// The mise release whose documented HTTP settings these constants cite; the
/// pin test requires it to be the release the workflows install.
pub const MISE_VERSION: &str = "2026.9.18";
/// mise `http_timeout` default ("30s", `settings.toml` at v2026.9.18): the
/// connect and each idle read of one HTTP attempt.
pub const MISE_HTTP_TIMEOUT: Duration = Duration::from_secs(30);
/// mise `http_retries` default (3) at v2026.9.18: transient failures, read
/// timeouts included, are retried this many times.
pub const MISE_HTTP_RETRIES: usize = 3;
/// mise's documented retry backoff at v2026.9.18 ("~200ms / ~1s / ~4s /
/// ~15s", with jitter the documentation does not bound).
pub const MISE_RETRY_BACKOFF: [Duration; 4] = [
    Duration::from_millis(200),
    Duration::from_secs(1),
    Duration::from_secs(4),
    Duration::from_secs(15),
];

/// One mise request that stalls on every attempt: each attempt's
/// `http_timeout` and the backoff before each retry. The fixture's isolated
/// environment overrides none of these settings, and every other request is
/// answered by the local fixture server. `fetch_remote_versions_timeout`
/// (20 s) is shorter than `http_timeout`, so it adds nothing.
#[cfg(test)]
pub fn mise_stalled_request() -> Duration {
    let attempts = u32::try_from(MISE_HTTP_RETRIES + 1).expect("mise attempts fit u32");
    MISE_HTTP_TIMEOUT.saturating_mul(attempts)
        + MISE_RETRY_BACKOFF[..MISE_HTTP_RETRIES]
            .iter()
            .sum::<Duration>()
}

/// The coverage job this process runs under, as its workflow records it: the
/// job start (`KURU_COVERAGE_JOB_STARTED`) and the job limit
/// (`KURU_COVERAGE_JOB_MINUTES`), or neither.
fn recorded_job() -> Result<Option<(u64, u64)>, String> {
    let read = |name: &str| match std::env::var(name) {
        Ok(value) => value
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("{name} is not whole seconds or minutes: {value}")),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(format!("read {name}: {error}")),
    };
    match (
        read("KURU_COVERAGE_JOB_STARTED")?,
        read("KURU_COVERAGE_JOB_MINUTES")?,
    ) {
        (Some(started), Some(minutes)) => Ok(Some((started, minutes))),
        (None, None) => Ok(None),
        (started, minutes) => Err(format!(
            "a coverage job records both its start and its limit, found start {started:?} \
             and limit {minutes:?}"
        )),
    }
}

/// Every `KURU_COVERAGE_JOB_MINUTES` the workflows give their coverage jobs.
#[cfg(test)]
pub fn workflow_job_minutes() -> Vec<u64> {
    read_workflow_minutes().unwrap_or_else(|error| panic!("{error}"))
}

fn read_workflow_minutes() -> Result<Vec<u64>, String> {
    let workflows =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let mut limits = Vec::new();
    for workflow in ["ci.yml", "native-tests.yml"] {
        let text = std::fs::read_to_string(workflows.join(workflow))
            .map_err(|error| format!("read {workflow}: {error}"))?;
        for value in text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("KURU_COVERAGE_JOB_MINUTES: \""))
        {
            let minutes = value
                .strip_suffix('"')
                .and_then(|minutes| minutes.parse::<u64>().ok())
                .ok_or_else(|| format!("{workflow} job limit is not minutes: {value}"))?;
            limits.push(minutes);
        }
    }
    if limits.is_empty() {
        return Err("no coverage job limit found".into());
    }
    Ok(limits)
}

fn unix_now() -> Result<u64, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .map_err(|_| "system clock precedes the Unix epoch".into())
}

/// A run that records no job (a local run, or the release workflow's ordinary
/// `mise run test` pass) gets a window starting at this process's first
/// bounded launch, with the shortest limit any coverage job has. In the
/// release `tests` job that window is not tied to the job's own start; see
/// the derivation record's follow-on.
static LOCAL_JOB: LazyLock<Result<(u64, u64), String>> = LazyLock::new(|| {
    let minutes = read_workflow_minutes()?
        .into_iter()
        .min()
        .ok_or("no coverage job limit found")?;
    Ok((unix_now()?, minutes))
});

/// Time left before the inner test deadline of the job `(started, minutes)`
/// at `now`, as `kuru_delivery::coverage::shard_deadline` places it inside the
/// job limit; a passed deadline is an error naming it.
pub fn remaining_at(job: (u64, u64), now: u64) -> Result<Duration, String> {
    let (started, minutes) = job;
    let deadline = kuru_delivery::coverage::shard_deadline(started, minutes)
        .map_err(|error| format!("{error:#}"))?;
    deadline
        .checked_sub(now)
        .filter(|seconds| *seconds > 0)
        .map(Duration::from_secs)
        .ok_or_else(|| {
            format!("the coverage job's inner test deadline {deadline} passed (now {now})")
        })
}

/// Bound for a launch with no product or vendor budget: wait for its event
/// until the running coverage job's inner test deadline. This is the deadline
/// the coverage orchestrator itself enforces on the test process, inside the
/// job's evidence reserve, so a stall is reported in the job by whichever of
/// the two observes it first. A run that records no job gets the window a
/// coverage job of the shortest limit gives a test that starts it. Coverage
/// jobs set the limit only on their test steps while the start persists for
/// the job, and only those steps run these binaries, so a run that records
/// one without the other is refused.
pub fn checked_job_deadline() -> Result<Duration, String> {
    let job = match recorded_job()? {
        Some(job) => job,
        None => LOCAL_JOB.clone()?,
    };
    remaining_at(job, unix_now()?)
}

#[cfg(test)]
pub fn until_job_deadline() -> Duration {
    checked_job_deadline().unwrap_or_else(|error| panic!("{error}"))
}
