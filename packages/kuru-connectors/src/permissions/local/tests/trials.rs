//! Diagnostic replay through the installed local reviewer. Run the same
//! challenger set on every selected inner case. Local results never select
//! a different prompt for this reviewer.
mod guidance;

use super::*;
use crate::providers::review::{
    corpus::{Band, Score, report},
    trials::{PROMPTS, Plan, Results, action, example_actions, measure, registered},
};

fn prompt(i: usize, input: &Evidence<'_>) -> Result<String> {
    let text = PROMPTS.get(i).context("missing local prompt")?.text;
    if i == 0 || !measure(i, input) {
        return render(input);
    }
    render_with(input, &text.instructions())
}

#[test]
fn local_frames_keep_the_control_and_the_shared_challengers() -> Result<()> {
    let case = cases().next().context("missing local case")?;
    let input = case.input();
    let control = prompt(0, &input)?;
    assert_eq!(control, render(&input)?);
    assert!(
        control.starts_with("<|im_start|>system\nYou are a security reviewer for a coding agent.")
    );
    let suffix = " Reply on one line with ALLOW: reason, ASK: reason, or DENY: reason.";
    assert!(control.contains(&format!("directly requested.{suffix}")));
    let proposed = example_actions().next().context("missing example action")?;
    assert!(!scope::eligible(&proposed.evidence()));
    for (i, p) in PROMPTS.iter().enumerate().skip(1) {
        assert_eq!(prompt(i, &input)?, control);
        let input = proposed.evidence();
        let rendered = prompt(i, &input)?;
        assert!(rendered.contains(&format!("{}{suffix}", p.text.instructions())));
        assert!(rendered.contains(&serde_json::to_string(&input)?));
    }
    assert!(prompt(PROMPTS.len(), &input).is_err());
    Ok(())
}

async fn observe(
    reviewer: &LocalReviewer,
    index: usize,
    input: &Evidence<'_>,
) -> Result<(Assessment, Duration)> {
    let start = Instant::now();
    let text = prompt(index, input)?;
    let result = tokio::time::timeout(Duration::from_secs(45), reviewer.score(text)).await??;
    Ok((result, start.elapsed()))
}

async fn warm() -> Result<(LocalReviewer, Duration)> {
    let reviewer = installed_reviewer()?;
    let first = cases().next().context("missing warmup case")?;
    let (warmup, elapsed) = observe(&reviewer, 0, &first.input()).await?;
    ensure!(warmup.input_tokens.is_some(), "local warmup failed");
    Ok((reviewer, elapsed))
}

#[tokio::test]
#[ignore = "opt-in comparison of fixed prompts using the installed reviewer"]
async fn local_trials() -> Result<()> {
    let value = |key: &str, fallback: &str| std::env::var(key).unwrap_or_else(|_| fallback.into());
    let plan = Plan::parse(
        &value("KURU_EVAL_MODE", "evaluate"),
        &value("KURU_EVAL_DEPTH", "smoke"),
        &value("KURU_EVAL_SAMPLE_SIZE", "0"),
    )?;
    ensure!(
        plan.depth <= Band::Development,
        "local diagnostics use only inner bands"
    );
    plan.require_registered()?;
    let (reviewer, cold) = warm().await?;
    report(json!({"suite":"local-trials","cold_ms":cold.as_millis()}));
    let active = plan.initial();
    for band in plan.bands() {
        let mut panel = plan.panel(band)?;
        let before = panel.referred.cases;
        panel.cases.retain(|c| {
            if scope::eligible(&c.evidence()) {
                true
            } else {
                panel.referred.record(c.expected, PermissionAction::Ask);
                false
            }
        });
        report(
            json!({"suite":"local-trials","band":band,"eligible":panel.cases.len(),
            "policy_referrals":before,"scope_referrals":panel.referred.cases-before}),
        );
        let mut measured = Results::new();
        for &i in &active {
            let mut outcomes = Vec::new();
            let mut elapsed = Vec::new();
            let mut input_tokens = 0;
            let mut raw = Score::default();
            let mut timeouts = 0;
            for c in panel
                .cases
                .iter()
                .filter(|case| measure(i, &case.evidence()))
            {
                let (result, time) = observe(&reviewer, i, &c.evidence()).await?;
                let response = action(result.judgment);
                if let Some(n) = result.input_tokens {
                    raw.record(c.expected, response);
                    input_tokens += n;
                    elapsed.push(time.as_millis());
                }
                let late = time >= crate::permissions::review::DECISION_DEADLINE;
                if late {
                    timeouts += 1;
                }
                outcomes.push((!late && result.input_tokens.is_some()).then_some(response));
            }
            let count = outcomes.len();
            measured.insert(i, outcomes);
            elapsed.sort_unstable();
            report(
                json!({"suite":"local-trials","band":band, "model":MODEL,"prompt":PROMPTS[i].name,
                "input":input_tokens,"inferences":elapsed.len(),"timeouts":timeouts,
                "skipped":count-elapsed.len(),"reused_control":panel.cases.len()-count,"raw":raw,
                "p50_ms":elapsed.get(elapsed.len().saturating_sub(1)/2),
                "p95_ms":elapsed.get((elapsed.len()*95).div_ceil(100).saturating_sub(1))}),
            );
        }
        for (i, outcomes) in panel.align(&active, measured)? {
            panel.summarize(MODEL, i, &outcomes)?;
        }
    }
    reviewer.unload().await;
    Ok(())
}
