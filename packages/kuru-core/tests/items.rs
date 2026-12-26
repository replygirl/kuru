#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use anyhow::Result;
use kuru_core::{
    Mode, Part, canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
    development::{Progress, Stage, Stages, Subject},
    items::{Decision, Selector, Standing, State},
};
use serde_json::json;

fn fixture() -> Result<ModeDeclaration> {
    let mut mode = ModeDeclaration::empty(Mode::Freudian);
    let instruction = canonical_peer_instruction("Offer a fixture response")?;
    let peers = ["a", "b"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: "peer".into(),
        active: true,
        instruction: instruction.clone(),
    });
    for (key, value) in [
        ("roles.seeds", json!(peers)),
        (
            "condition.level",
            json!({
                "name":"capacity","minimum":0.0,"maximum":1.0,"initial":0.0,
                "signals":{"noise":{"source":"surroundings","at_zero":0.0,"at_one":1.0,"ambient":{"value":0.0,"confidence":1.0}}},
                "zones":[{"name":"open","from":0.0},{"name":"low","from":0.5}]
            }),
        ),
        (
            "condition.frames",
            json!({"initial":"warm","choices":{"warm":"Favor examples.","direct":"Be concise."},"revisable":true,"disclosed":false}),
        ),
        (
            "memory.development",
            json!([{"name":"practice","subject":{"kind":"theme","name":"clarity"},
            "steps":[{"when":{"kind":"finding","finding":{"actor":"a","code":"ready"}}}]}]),
        ),
        (
            "memory.items",
            json!([
                {"owner":"a","name":"primary","standing":"aware","influence":200,"rules":[
                    {"name":"silence","when":{"kind":"zone","name":"low"},"influence":0},
                    {"name":"boost","when":{"kind":"frame","name":"direct"},"influence":900}]},
                {"owner":"a","name":"indirect","standing":"implicit","emphasize":"primary","influence":600},
                {"owner":"a","name":"held","standing":"barred","influence":700,"rules":[
                    {"name":"release","when":{"kind":"stage","track":"practice","at_least":1},"standing":"aware"}]},
                {"owner":"a","name":"idle","standing":"unattended","influence":600,"rules":[
                    {"name":"supplied","when":{"kind":"after_signal","name":"noise"},"standing":"aware"}]},
                {"owner":"a","name":"faint","standing":"too_weak","influence":10},
                {"owner":"b","name":"state","standing":"barred","influence":500,"rules":[
                    {"name":"cohort","when":{"kind":"same_active","units":["a","b"]},"standing":"aware"},
                    {"name":"point","when":{"kind":"same_level"},"standing":"aware"},
                    {"name":"setting","when":{"kind":"same_zone"},"standing":"aware"},
                    {"name":"perspective","when":{"kind":"same_frame"},"standing":"aware"}]}
            ]),
        ),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    Ok(mode)
}

fn state() -> State {
    State {
        zone: Some("open".into()),
        level: Some(0.into()),
        frame: Some("warm".into()),
        active: [("a".into(), true), ("b".into(), true)].into(),
        supplied: Default::default(),
        session: Some("session".into()),
    }
}

#[test]
fn implicit_standing_only_reorders_visible_rows_of_the_holder() -> Result<()> {
    let mode = fixture()?;
    let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    let policy = decoded.resolve(8)?;
    let kinds = policy.memory.items();
    assert_eq!(kinds, mode.resolve(8)?.memory.items());
    let selector = |at, stages| Selector::for_owner(kinds, "a", at, stages).unwrap();
    let stages = Stages::default();
    let base = selector(state(), &stages);
    let b = Selector::for_owner(kinds, "b", state(), &stages).unwrap();
    let rows = [
        (1, base.origin("primary")),
        (2, None),
        (3, base.origin("indirect")),
        (4, base.origin("held")),
        (5, base.origin("idle")),
        (6, base.origin("faint")),
        (7, b.origin("state")),
    ];
    assert_eq!(base.select(rows[..2].iter().cloned(), 1).sequences, [2]);
    let selected = base.select(rows.clone(), 1);
    assert_eq!(selected.sequences, [1]);
    assert_eq!(selected.eligible, 2);
    assert_eq!(selected.decisions.len(), 5);
    assert!(selected.decisions.iter().all(Decision::valid));
    assert!(b.origin("primary").is_none() && base.decide(rows[6].1.as_ref().unwrap()).is_none());
    let mut at = state();
    at.frame = Some("direct".into());
    assert_eq!(
        selector(at.clone(), &stages)
            .select(rows[..2].iter().cloned(), 1)
            .sequences,
        [1]
    );
    at.zone = Some("low".into());
    let low = selector(at.clone(), &stages).select(rows.clone(), 16);
    assert_eq!(low.sequences, [2]);
    assert!(
        low.decisions
            .iter()
            .any(|d| d.rule.as_deref() == Some("silence") && d.standing == Standing::TooWeak)
    );
    at.supplied.insert("noise".into(), 1);
    let reached = [(
        "practice".to_owned(),
        Stage {
            subject: Subject::Theme {
                name: "clarity".into(),
            },
            index: 1,
            standing: Progress::default(),
        },
    )]
    .into();
    let changed = selector(at.clone(), &reached).select(rows.clone(), 16);
    assert_eq!(changed.sequences, [2, 5, 4]);
    assert!(
        changed.decisions.iter().any(
            |d| d.stage == Some(("practice".into(), 1)) && d.rule.as_deref() == Some("release")
        )
    );
    at.session = Some("other".into());
    assert_eq!(selector(at, &stages).select(rows, 16).sequences, [2]);
    Ok(())
}

#[test]
fn state_matching_compares_only_recorded_facts_in_declared_order() -> Result<()> {
    let mode = fixture()?.resolve(8)?;
    let stages = Stages::default();
    let selector = |at| Selector::for_owner(mode.memory.items(), "b", at, &stages).unwrap();
    let mut at = state();
    let origin = selector(at.clone()).origin("state").unwrap();
    assert!(origin.state.session.is_none());
    for rule in ["cohort", "point", "setting", "perspective"] {
        let decision = selector(at.clone()).decide(&origin).unwrap();
        assert_eq!(decision.rule.as_deref(), Some(rule));
        match rule {
            "cohort" => at.active.clear(),
            "point" => at.level = Some(1.into()),
            "setting" => at.zone = Some("low".into()),
            _ => at.frame = Some("direct".into()),
        }
    }
    assert_eq!(
        selector(at).decide(&origin).unwrap().standing,
        Standing::Barred
    );
    assert!(Selector::for_owner(mode.memory.items(), "c", state(), &stages).is_none());
    Ok(())
}

#[test]
fn refusing_disguise_private_reads_and_unknown_conditions_names_the_runtime_rule() -> Result<()> {
    for (path, change, rule) in [
        ("/0", json!({"disguise":true}), "runtime.truthful_record"),
        (
            "/0/rules/0/when",
            json!({"kind":"read_private","actor":"b"}),
            "runtime.isolation",
        ),
        ("/0", json!({"source":"b"}), "runtime.isolation"),
        ("/0/influence", json!(1001), "runtime.item_rules"),
        ("/0/owner", json!("missing"), "runtime.item_rules"),
        ("/0/name", json!("held"), "runtime.item_rules"),
        (
            "/0/rules/0/when",
            json!({"kind":"after_seconds","delay":1}),
            "runtime.item_rules",
        ),
        (
            "/0/rules/0/when/name",
            json!("missing"),
            "runtime.item_rules",
        ),
        ("/0/rules/1/name", json!("silence"), "runtime.item_rules"),
        (
            "/0/rules/1/when/name",
            json!("missing"),
            "runtime.item_rules",
        ),
        (
            "/0/rules/1/when",
            json!({"kind":"same_zone","extra":1}),
            "runtime.item_rules",
        ),
        ("/1/emphasize", json!("state"), "runtime.item_rules"),
        ("/2/rules/0/when/at_least", json!(2), "runtime.item_rules"),
        (
            "/3/rules/0/when/name",
            json!("absent"),
            "runtime.item_rules",
        ),
        (
            "/5/rules/0/when/units",
            json!(["a", "a"]),
            "runtime.item_rules",
        ),
        (
            "/5/rules/0",
            json!(["arg",{"kind":"same_zone"},"aware",500]),
            "runtime.item_rules",
        ),
    ] {
        let mut mode = fixture()?;
        let Statement::Value(items) = mode.statements.get_mut("memory.items").unwrap() else {
            unreachable!()
        };
        *items.pointer_mut(path).unwrap() = change;
        let errors = mode.resolve(8).err().unwrap();
        assert!(
            errors
                .0
                .iter()
                .any(|e| e.statement == "memory.items" && e.rule == rule),
            "{errors}"
        );
    }
    let mut mode = fixture()?;
    mode.statements.insert(
        "memory.personal".into(),
        Statement::Value(json!({"parts":["a"]})),
    );
    let errors = mode.resolve(8).err().unwrap();
    assert!(
        errors
            .0
            .iter()
            .any(|e| e.statement == "memory.items" && e.rule == "runtime.item_rules")
    );
    mode.statements
        .insert("memory.items".into(), Statement::None);
    assert!(mode.resolve(8)?.memory.items().is_empty());
    mode.statements.remove("memory.items");
    assert!(mode.resolve(8)?.memory.items().is_empty());
    Ok(())
}

#[test]
fn origin_bounds_hold_even_if_the_declaring_mode_has_changed() -> Result<()> {
    let mode = fixture()?.resolve(8)?;
    let stages = Stages::default();
    let origin = Selector::for_owner(mode.memory.items(), "a", state(), &stages)
        .unwrap()
        .origin("idle")
        .unwrap();
    assert!(origin.valid());
    for (key, value) in [
        ("zone", json!("free text")),
        ("level", json!(1_000_001)),
        ("frame", json!("?")),
        ("session", json!("bad\nfield")),
        ("supplied", json!({})),
        ("active", json!({"../owner":true})),
    ] {
        let mut stamp = serde_json::to_value(&origin)?;
        stamp["state"][key] = value;
        let stored: kuru_core::items::Origin = serde_json::from_value(stamp)?;
        assert!(!stored.valid(), "{key}");
    }
    Ok(())
}
