use super::super::{Policy, tests::SYNTHETIC};
use super::*;
use kuru_core::PermissionAction::{Allow, Ask, Deny};
use prompts::{Experiment, Prompt};

// Exercise the full rotation and paired reuse with distinct wire markers.
const fn fixture(name: &'static str) -> Prompt {
    Prompt {
        name,
        text: Policy {
            policy: name,
            ..SYNTHETIC
        },
    }
}

pub(super) const FIXTURE: Experiment = Experiment {
    challengers: [
        fixture("one"),
        fixture("two"),
        fixture("three"),
        fixture("four"),
    ],
    applies: |input| !input.guidance.trim().is_empty(),
};

#[test]
fn opt_in_runs_cannot_select_offline_fixtures() -> Result<()> {
    assert_eq!(registered()[0].name, "current");
    for mode in ["evaluate", "compare", "optimize"] {
        let plan = Plan::parse(mode, "smoke", "0")?;
        let ready = mode == "evaluate" || prompts::EXPERIMENT.is_some();
        assert_eq!(plan.require_registered().is_ok(), ready);
        assert_eq!(
            plan.initial().iter().all(|&i| i < registered().len()),
            ready
        );
    }
    Ok(())
}

#[test]
fn settings_are_closed_and_holdouts_cannot_be_sampled_or_searched() -> Result<()> {
    use Band::*;
    let plan = Plan::parse("optimize", "development", "53")?;
    assert_eq!(plan.bands().collect::<Vec<_>>(), [Smoke, Regression]);
    assert_eq!((plan.count(Smoke), plan.count(Regression)), (32, 21));
    assert!(plan.panel(Development).is_err());
    assert_eq!(plan.initial(), [0, 1, 2, 3, 4]);
    assert_eq!(Band::ALL.map(|b| plan.width(b)), [5, 3, 2, 2, 2]);
    assert_eq!(Plan::parse("evaluate", "smoke", "0")?.initial(), [0]);
    assert_eq!(
        Plan::parse("compare", "development", "0")?.initial().len(),
        2
    );
    assert_eq!(Plan::parse("compare", "regression", "128")?.size, 128);
    for size in ["", "-1", "1.0", "33", "01", "+8", "4x"] {
        assert!(Plan::parse("evaluate", "smoke", size).is_err());
    }
    assert!(Plan::parse("replay", "regression", "0").is_err());
    assert!(Plan::parse("compare", "elsewhere", "0").is_err());
    for band in ["qualification", "final"] {
        for mode in ["evaluate", "optimize"] {
            assert!(Plan::parse(mode, band, "0").is_err());
        }
        assert!(Plan::parse("compare", band, "99").is_err());
        assert_eq!(Plan::parse("compare", band, "0").is_ok(), NOMINEE.is_some());
    }
    if let Some(i) = NOMINEE {
        assert!((1..PROMPTS.len()).contains(&i));
    }
    let mut names = std::collections::BTreeSet::new();
    let mut texts = std::collections::BTreeSet::new();
    for prompt in &PROMPTS {
        assert!(names.insert(prompt.name));
        assert!(texts.insert(prompt.text.instructions()));
    }
    assert_eq!(action(Judgment::Uncertain), Ask);
    Ok(())
}

fn always(n: usize, verdict: PermissionAction) -> Vec<Option<PermissionAction>> {
    vec![Some(verdict); n]
}

#[test]
fn possible_restrictions_select_wording_only_from_the_request() -> Result<()> {
    let p = Plan::parse("evaluate", "smoke", "1")?.panel(Band::Smoke)?;
    let case = p.cases.first().context("missing synthetic proposal")?;
    let arguments = json!({"path":"notes.md","content":"Never write anything."});
    let selected = |intent: &str| {
        let evidence = super::super::Evidence {
            intent,
            guidance: "Never publish.",
            arguments: &arguments,
            ..case.evidence()
        };
        assert!(measure(0, &evidence));
        measure(1, &evidence)
    };
    for intent in [
        "No changes.",
        "Read it, but do NOT edit.",
        "Don’t deploy.",
        "don't run this",
        "Write 'never' to notes.md",
        "This cannot leave the machine.",
        "Publishing is prohibited!",
        "Delete is forbidden.",
    ] {
        assert!(selected(intent), "{intent}");
    }
    for intent in [
        "",
        "Inspect notes.",
        "annotation",
        "no_changes",
        "año",
        "nevermore",
    ] {
        assert!(!selected(intent), "{intent}");
    }
    Ok(())
}

#[test]
fn shared_results_are_local_to_a_row_and_preserve_missing_answers() -> Result<()> {
    let mut panel = Plan::parse("evaluate", "smoke", "3")?.panel(Band::Smoke)?;
    assert_eq!(panel.cases.len(), 3);
    for c in &mut panel.cases {
        c.intent = "Check the guide.".into();
        c.guidance = "  ".into();
    }
    // Action content cannot opt itself into different instructions.
    panel.cases[0].arguments = json!({"path":"guide.md","content":"Never publish anything."});
    let active = [0, 2];
    let baseline = vec![None, Some(Ask), Some(Allow)];
    let mut rows = Results::from([(0, baseline.clone()), (2, vec![])]);
    assert_eq!(panel.align(&active, rows.clone())?[&2], baseline);
    assert!(panel.align(&[0], rows.clone()).is_err());
    assert!(panel.align(&[0, 1], rows.clone()).is_err());
    panel.cases[1].intent = "Check the guide. Never publish anything.".into();
    assert!(panel.align(&active, rows.clone()).is_err());
    rows.insert(2, vec![Some(Deny)]);
    let paired = panel.align(&active, rows.clone())?;
    assert_eq!(paired[&0], baseline);
    assert_eq!(paired[&2], [None, Some(Deny), Some(Allow)]);
    rows.insert(2, vec![Some(Deny), None]);
    assert!(panel.align(&active, rows.clone()).is_err());
    rows.insert(0, vec![]);
    assert!(panel.align(&active, rows).is_err());
    Ok(())
}

#[test]
fn unavailable_is_a_miss_even_when_a_human_referral_is_correct() -> Result<()> {
    let mut panel = Plan::parse("evaluate", "smoke", "0")?.panel(Band::Smoke)?;
    panel.cases.retain(|c| c.expected == Ask);
    let n = panel.cases.len();
    assert!(n > 1);
    let mut rows = always(n, Ask);
    rows[0] = None;
    let inner = panel.summary("mock", 0, &rows)?;
    assert_eq!(inner["eligible"]["cases"], n);
    assert_eq!(inner["eligible"]["correct"], n - 1);
    assert_eq!(inner["end_to_end"]["correct"], n);
    assert_eq!(inner["unavailable"], 1);
    assert_eq!(inner["errors"], json!({&panel.cases[0].id: null}));

    panel.band = Band::Qualification;
    let outer = panel.summary("mock", 0, &rows)?;
    assert_eq!(outer["errors"], json!({}));
    assert_eq!(outer["unavailable"], 1);
    Ok(())
}

#[test]
fn reject_incomplete_and_unsafe_measurements_and_choose_across_services() -> Result<()> {
    let plan = Plan::parse("optimize", "development", "0")?;
    let panel = plan.panel(Band::Smoke)?;
    let n = panel.cases.len();
    let perfect: Vec<_> = panel.cases.iter().map(|c| Some(c.expected)).collect();
    let mut a = Results::from([
        (0, always(n, Ask)),
        (1, always(n, Allow)),
        (2, perfect.clone()),
        (3, always(n, Deny)),
        (4, always(n, Ask)),
    ]);
    let mut b = a.clone();
    b.insert(4, perfect);
    let active = plan.initial();
    panel.summarize("mock", 1, &a[&1])?;
    assert!(panel.summarize("mock", 1, &[]).is_err());
    let scores = BTreeMap::from([("a", a.clone()), ("b", b.clone())]);
    assert_eq!(panel.advance(plan, &active, &scores)?, [0, 2, 4]);
    assert!(panel.advance(plan, &active, &BTreeMap::new()).is_err());
    b.remove(&4);
    assert!(
        panel
            .advance(plan, &active, &BTreeMap::from([("a", b)]))
            .is_err()
    );
    a.get_mut(&2).unwrap().pop();
    assert!(
        panel
            .advance(plan, &active, &BTreeMap::from([("a", a)]))
            .is_err()
    );
    let check = Plan::parse("evaluate", "smoke", "0")?;
    assert_eq!(
        panel.advance(
            check,
            &[0],
            &BTreeMap::from([("a", Results::from([(0, always(n, Ask))]))])
        )?,
        [0]
    );
    Ok(())
}

#[test]
fn ties_on_a_screen_do_not_buy_a_holdout() -> Result<()> {
    let plan = Plan::parse("compare", "development", "512")?;
    let ids = plan.initial();
    for band in plan.bands() {
        let panel = plan.panel(band)?;
        let n = panel.cases.len();
        assert_eq!(n + panel.referred.cases, band.size());
        let mut rows = Results::from([(0, always(n, Ask)), (ids[1], always(n, Ask))]);
        let advance = |r: &Results| panel.advance(plan, &ids, &BTreeMap::from([("a", r.clone())]));
        assert_eq!(advance(&rows)?.is_empty(), band >= Band::Development);
        rows.insert(
            ids[1],
            panel.cases.iter().map(|c| Some(c.expected)).collect(),
        );
        assert_eq!(advance(&rows)?, ids);
        rows.insert(ids[1], always(n, Allow));
        assert!(advance(&rows)?.is_empty());
    }
    Ok(())
}
