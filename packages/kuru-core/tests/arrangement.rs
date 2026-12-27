use anyhow::Result;
use kuru_core::{
    Mode, Part,
    arrangement::Arrangement,
    canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
};
use serde_json::{Value, json};

fn fixture() -> Result<ModeDeclaration> {
    let mut mode = ModeDeclaration::empty(Mode::default());
    let instruction = canonical_peer_instruction("A fixture")?;
    let peers = ["a", "b", "c"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: id.into(),
        active: true,
        instruction: instruction.clone(),
    });
    mode.statements
        .insert("roles.seeds".into(), Statement::Value(json!(peers)));
    Ok(mode)
}

fn resolved(items: &[(&str, Value)]) -> Result<Arrangement> {
    let mut mode = fixture()?;
    for (key, value) in items {
        mode.statements
            .insert((*key).into(), Statement::Value(value.clone()));
    }
    let roundtrip: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    assert_eq!(roundtrip, mode);
    let before = mode.resolve(16)?.arrangement;
    let after = roundtrip.resolve(16)?.arrangement;
    assert_eq!(before, after);
    Ok((*after).clone())
}

#[test]
fn independently_declared_arrangements_default_to_no_effect() -> Result<()> {
    let mut mode = fixture()?;
    for (key, source) in [
        ("layout.order", "no_ranking"),
        ("layout.regions", "no_regions"),
        ("layout.links", "no_links"),
        ("layout.outside", "no_outside_contacts"),
    ] {
        assert_eq!(mode.resolve(16)?.inspection.defaults[key].source, source);
        mode.statements.insert(key.into(), Statement::None);
    }
    assert_eq!(*mode.resolve(16)?.arrangement, Arrangement::default());
    let arrangement = resolved(&[
        ("layout.regions", json!({"near":["a","b"]})),
        (
            "layout.order",
            json!({"tiers":[{"region":"near"},{"unit":"c"}],"return_after":2}),
        ),
        (
            "layout.links",
            json!([
                {"from":{"unit":"c"},"to":{"region":"near"},"strength":0.7,
                 "effect":{"reach":{"distance":0.5}},"on_report":{"at_least":0.8,"by":-0.25}},
                {"from":{"unit":"b"},"to":{"unit":"a"},"strength":0.3,"effect":"raise"}
            ]),
        ),
        (
            "layout.outside",
            json!([
                {"party":"person","unit":"a","on_input":0.1,"after_reply":0.2},
                {"party":"group","unit":"b","on_input":0.3,"after_reply":0.4},
                {"party":"surroundings","unit":"c","on_input":0.5,"after_reply":0.6}
            ]),
        ),
    ])?;
    assert_eq!(arrangement.order.unwrap().return_after, 2);
    assert_eq!(arrangement.links[0].on_report.unwrap().by, -0.25);
    assert_eq!(arrangement.outside.len(), 3);
    Ok(())
}

#[test]
fn unsafe_layouts_name_the_statement_and_rule() -> Result<()> {
    let link = json!({"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.6,"effect":"suppress"});
    let changed = |key: &str, value: Value| {
        let mut edge = link.clone();
        edge[key] = value;
        json!([edge])
    };
    for (key, value, rule) in [
        (
            "layout.order",
            json!({"tiers":[{"unit":"a"},{"unit":"b"},{"unit":"a"}],"return_after":1}),
            "runtime.order",
        ),
        (
            "layout.order",
            json!({"tiers":[{"unit":"a"},{"unit":"b"}],"return_after":1,"commands":true}),
            "runtime.equal_peers",
        ),
        (
            "layout.order",
            json!({"tiers":[{"unit":"a"},{"unit":"b"}],"return_after":0}),
            "runtime.order",
        ),
        (
            "layout.order",
            json!({"tiers":[{"region":"front"},{"unit":"b"}],"return_after":1}),
            "runtime.order",
        ),
        (
            "layout.order",
            json!({"tiers":[{"unit":"invalid"},{"unit":"a"}],"return_after":1}),
            "runtime.order",
        ),
        (
            "layout.order",
            json!({"tiers":[{"unit":"a"}],"return_after":1}),
            "runtime.order",
        ),
        ("layout.regions", json!({"":["a"]}), "runtime.reach"),
        (
            "layout.regions",
            json!({"front":["a","a"]}),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("to", json!({"unit":"a"})),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("from", json!({"unit":"missing"})),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("strength", json!(1.1)),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("strength", json!(-0.1)),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("effect", json!({"reach":{"distance":-1}})),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("effect", json!("command")),
            "runtime.equal_peers",
        ),
        (
            "layout.links",
            changed("on_report", json!({"at_least":0.0,"by":0.0})),
            "runtime.reach",
        ),
        (
            "layout.links",
            changed("on_report", json!({"at_least":2.0,"by":0.6})),
            "runtime.reach",
        ),
        (
            "layout.outside",
            json!([{"party":"person","unit":"a","on_input":1.1,"after_reply":0.5}]),
            "runtime.current_signal",
        ),
        (
            "layout.outside",
            json!([{"party":"group","unit":"unknown","on_input":0.1,"after_reply":0.5}]),
            "runtime.current_signal",
        ),
    ] {
        let mut mode = fixture()?;
        mode.statements.insert(key.into(), Statement::Value(value));
        let errors = mode.resolve(16).err().expect("rejected");
        assert!(
            errors
                .0
                .iter()
                .any(|error| error.statement == key && error.rule == rule),
            "{errors}"
        );
    }
    Ok(())
}

use kuru_core::arrangement::{Exchange, Observation, Progress, Reason};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn an_opportunity_can_pass_skip_rest_and_return_by_completed_turn() -> Result<()> {
    let layout = resolved(&[(
        "layout.order",
        json!({
            "tiers":[{"unit":"a"},{"unit":"b"}],"return_after":2
        }),
    )])?;
    let available = BTreeSet::from(["a".to_owned(), "b".to_owned(), "c".to_owned()]);
    let start = Progress::default();
    assert_eq!(
        layout.opportunity(&start, &available, None),
        Some((0, Reason::First))
    );
    assert_eq!(
        layout.opportunity(&start, &available, Some(0)),
        Some((1, Reason::Failed))
    );
    assert_eq!(
        layout.opportunity(&start, &available, Some(1)),
        Some((2, Reason::Failed))
    );
    assert_eq!(layout.opportunity(&start, &available, Some(2)), None);
    let sole = BTreeSet::from(["b".to_owned()]);
    assert_eq!(
        layout.opportunity(&start, &sole, None),
        Some((1, Reason::Unavailable))
    );
    let reports = BTreeMap::new();
    let (rest, _) = layout.settle(&start, Some(1), &reports, None);
    layout.validate_progress(&rest)?;
    assert_eq!(
        layout.opportunity(&rest, &available, None),
        Some((1, Reason::Recovering))
    );
    assert_eq!(
        layout.opportunity(&rest, &BTreeSet::from(["a".into()]), None),
        Some((0, Reason::Return))
    );
    let (ready, _) = layout.settle(&rest, Some(1), &reports, None);
    assert_eq!(
        layout.opportunity(&ready, &available, None),
        Some((0, Reason::Return))
    );
    let (clear, _) = layout.settle(&ready, Some(0), &reports, None);
    assert_eq!(clear, start);
    assert_eq!(layout.settle(&rest, None, &reports, None).0, ready);
    Ok(())
}

#[test]
fn a_failed_recovery_tier_yields_to_the_earlier_tiers_it_was_resting() -> Result<()> {
    let layout = resolved(&[(
        "layout.order",
        json!({
            "tiers":[{"unit":"a"},{"unit":"b"},{"unit":"c"}],"return_after":3
        }),
    )])?;
    let peers =
        |ids: &[&str]| -> BTreeSet<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
    let reports = BTreeMap::new();
    let (rest, _) = layout.settle(&Progress::default(), Some(1), &reports, None);
    assert_eq!(
        layout.opportunity(&rest, &peers(&["a", "b", "c"]), None),
        Some((1, Reason::Recovering))
    );
    // A later tier still goes first. The resting one follows it.
    assert_eq!(
        layout.opportunity(&rest, &peers(&["a", "c"]), Some(1)),
        Some((2, Reason::Failed))
    );
    assert_eq!(
        layout.opportunity(&rest, &peers(&["a"]), Some(2)),
        Some((0, Reason::Failed))
    );
    assert_eq!(layout.opportunity(&rest, &peers(&[]), Some(0)), None);
    // Its answer ends the recovery, as it would on a later turn.
    let (clear, _) = layout.settle(&rest, Some(0), &reports, None);
    assert_eq!(clear, Progress::default());
    // Outside a recovery, an earlier tier has already had its turn.
    assert_eq!(layout.opportunity(&clear, &peers(&["a"]), Some(1)), None);
    Ok(())
}

#[test]
fn a_region_moves_once_per_completed_turn_and_only_in_its_own_direction() -> Result<()> {
    let layout = resolved(&[
        ("layout.regions", json!({"near":["a","b"]})),
        (
            "layout.links",
            json!([
                {"from":{"region":"near"},"to":{"unit":"c"},"effect":{"reach":{"distance":0.6}},
                "strength":0.5,"on_report":{"at_least":0.8,"by":0.25}}
            ]),
        ),
    ])?;
    let start = Progress::default();
    assert_eq!(layout.blocked(&start, "a", "c"), Some(0));
    assert_eq!(layout.blocked(&start, "c", "a"), None);
    let reports = BTreeMap::from([("a".into(), 0.8), ("b".into(), 1.0)]);
    let (stronger, events) = layout.settle(&start, None, &reports, None);
    assert_eq!(
        events,
        [Observation::Strength {
            link: 0,
            strength: 0.75
        }]
    );
    assert_eq!(layout.blocked(&stronger, "b", "c"), None);
    let restored: Progress = serde_json::from_value(serde_json::to_value(&stronger)?)?;
    layout.validate_progress(&restored)?;
    assert_eq!(restored, stronger);
    let (full, events) = layout.settle(&stronger, None, &reports, None);
    assert_eq!(
        events,
        [Observation::Strength {
            link: 0,
            strength: 1.0
        }]
    );
    assert!(layout.settle(&full, None, &reports, None).1.is_empty());
    for bad in [
        json!({"recovery":{"tier":0,"remaining":4}}),
        json!({"strengths":{"0":2.0}}),
        json!({"strengths":{"1":0.5}}),
        json!({"replied":[9]}),
    ] {
        let progress: Progress = serde_json::from_value(bad)?;
        assert!(layout.validate_progress(&progress).is_err());
    }
    Ok(())
}

#[test]
fn reciprocal_adjustments_read_the_original_source_and_never_admit_a_target() -> Result<()> {
    for (effect, expected) in [
        ("suppress", 0.125),
        ("charge", 0.75),
        ("release", 0.5),
        ("raise", 0.5),
    ] {
        let layout = resolved(&[(
            "layout.links",
            json!([
                {"from":{"unit":"a"},"to":{"unit":"b"},"effect":effect,"strength":1.0},
                {"from":{"unit":"b"},"to":{"unit":"a"},"effect":"charge","strength":1.0}
            ]),
        )])?;
        let mut levels = BTreeMap::from([("a".into(), 0.5), ("b".into(), 0.25)]);
        let admitted = BTreeSet::from(["a".into(), "b".into()]);
        let start = Progress::default();
        let events = layout.influence(&start, &admitted, &mut levels, true);
        assert_eq!(levels["b"], expected);
        assert_eq!(levels["a"], 0.75);
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|event| event.valid()));
        let mut levels = BTreeMap::from([("a".into(), 1.0)]);
        assert!(
            layout
                .influence(&start, &BTreeSet::from(["a".into()]), &mut levels, true)
                .is_empty()
        );
        assert!(!levels.contains_key("b"));
    }
    Ok(())
}

#[test]
fn only_a_recorded_exchange_selects_the_follow_up_rule() -> Result<()> {
    let layout = resolved(&[(
        "layout.outside",
        json!([
            {"party":"person","unit":"b","on_input":0.3,"after_reply":0.75}
        ]),
    )])?;
    let start = Progress::default();
    let mut levels = BTreeMap::new();
    let admitted = BTreeSet::from(["b".into()]);
    assert!(
        layout
            .influence(&start, &admitted, &mut levels, false)
            .is_empty()
    );
    assert!(
        layout
            .influence(&start, &BTreeSet::new(), &mut levels, true)
            .is_empty()
    );
    assert!(levels.is_empty());
    let incoming = layout.influence(&start, &admitted, &mut levels, true);
    assert_eq!(levels["b"], 0.3);
    assert!(matches!(
        &incoming[..],
        [Observation::Contact {
            exchange: Exchange::Input,
            ..
        }]
    ));
    let (seen, events) = layout.settle(&start, None, &BTreeMap::new(), Some("b"));
    assert!(matches!(
        &events[..],
        [Observation::Contact {
            exchange: Exchange::Reply,
            ..
        }]
    ));
    layout.validate_progress(&seen)?;
    let follow = layout.influence(&seen, &admitted, &mut levels, true);
    assert!(matches!(
        &follow[..],
        [Observation::Contact {
            exchange: Exchange::FollowUp,
            ..
        }]
    ));
    assert_eq!(levels["b"], 0.75);
    assert_eq!(layout.settle(&seen, None, &BTreeMap::new(), None).0, start);
    Ok(())
}
