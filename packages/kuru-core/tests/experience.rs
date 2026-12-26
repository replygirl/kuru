#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use std::collections::BTreeSet;

use anyhow::Result;
use kuru_core::{
    Mode, Part, canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
    development::{
        Finding, Observations, Progress, Stages, Values, apply_effects, evaluate, validate_stages,
    },
    participation::Shape,
};
use serde_json::{Value, json};

fn fixture() -> Result<ModeDeclaration> {
    let mut mode = ModeDeclaration::empty(Mode::default());
    let instruction = canonical_peer_instruction("Offer a fixture response")?;
    let peers = ["a", "b", "c"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: if id == "a" { "guide" } else { "peer" }.into(),
        instruction: instruction.clone(),
        active: true,
    });
    let observed = json!({"actor":"a","code":"moved"});
    let when = json!({"kind":"misfit","finding":observed});
    let effects = json!([
        {"action":"form","peer":{"name":"New","role":"guide","instruction":"Compare two alternatives."}},
        {"action":"revise","id":"a","role":"peer"},
        {"action":"revise","id":"b","standing":"dormant"},
        {"action":"revise","id":"c","standing":"archived"}
    ]);
    let development = json!([
        {"name":"topics","subject":{"kind":"theme","name":"clarity"},"steps":[
            {"when":when,"standing":"stalled","effects":effects},
            {"when":{"kind":"contradiction","finding":{"actor":"a","code":"resolved"}},"standing":"reopened"}
        ]},
        {"name":"twosome","subject":{"kind":"pair","members":["a","b"]},"steps":[{"when":when}]},
        {"name":"edge","subject":{"kind":"relationship","relationship":"alliance","members":["a","b"]},
         "steps":[{"when":when,"standing":"reopened"}]}
    ]);
    let experience = json!([
        {"field":{"kind":"threshold","part":"a"},"minimum":200,"initial":200,"maximum":600,
         "changes":[{"finding":observed,"by":250}]},
        {"field":{"kind":"range","part":"a"},"minimum":0,"initial":800,"maximum":1000,
         "changes":[{"finding":observed,"by":-200}]},
        {"field":{"kind":"strength","part":"a"},"minimum":100,"initial":800,"maximum":1000,
         "changes":[{"finding":observed,"by":-300}]},
        {"field":{"kind":"capacity"},"minimum":1,"initial":2,"maximum":3,
         "changes":[{"finding":observed,"by":1}]}
    ]);
    for (key, value) in [
        ("roles.seeds", json!(peers)),
        ("memory.development", development),
        ("memory.experience", experience),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    Ok(mode)
}

fn finding(code: &str) -> Finding {
    Finding {
        actor: "a".into(),
        code: code.into(),
    }
}

#[test]
fn stages_preserve_subjects_effect_order_and_identity() -> Result<()> {
    let mode = fixture()?;
    let restored: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    assert_eq!(restored, mode);
    let profile = restored.resolve(8)?;
    profile.validate(8)?;
    let tracks = profile.memory.development();
    let plan = profile
        .memory
        .consolidation_plan(&profile.roles.authored_order());
    let mut observed = Observations::default();
    observed.findings.insert(finding("moved"));
    let step =
        |previous: &Stages, obs: &Observations| evaluate(tracks, previous, obs, plan.clone());
    let original = step(&Stages::new(), &observed)?;
    assert_eq!(original, step(&Stages::new(), &observed)?);
    let (stages, _) = original;
    assert_eq!(stages["topics"].standing, Progress::Stalled);
    assert_eq!(stages["twosome"].standing, Progress::InProgress);
    assert_eq!(stages["edge"].standing, Progress::Reopened);
    observed.findings.insert(finding("resolved"));
    let (mut next, _) = step(&stages, &observed)?;
    assert_eq!(next["topics"].standing, Progress::Reopened);
    assert_eq!(next["twosome"], stages["twosome"]);
    next.get_mut("topics").unwrap().standing = Progress::Stalled;
    assert!(validate_stages(tracks, &next).is_err());

    let seeds = profile.roles.seeds();
    let mut parts = seeds.clone();
    let apply = |parts: &mut Vec<Part>| {
        apply_effects(&tracks[0], 1, "fixture", &profile.units, &seeds, parts)
    };
    let effects = apply(&mut parts)?;
    assert_eq!(
        effects.iter().map(|entry| entry.index).collect::<Vec<_>>(),
        [3, 0, 1, 2]
    );
    assert!(parts[3].active && !parts[1].active && !parts[2].active);
    assert_eq!(parts[0].role, "peer");
    let retained = parts.pop().unwrap();
    let mut archived = retained.clone();
    archived.active = false;
    let mut reopened = seeds.clone();
    reopened.push(archived);
    apply(&mut reopened)?;
    assert_eq!(reopened[3], retained);
    assert!(apply(&mut reopened).is_err());
    reopened[3].active = false;
    reopened[3].instruction = "different".into();
    assert!(apply(&mut reopened).is_err());
    Ok(())
}

#[test]
fn signal_settings_are_bounded_replayable_and_cannot_grow_a_shortlist() -> Result<()> {
    let profile = fixture()?.resolve(8)?;
    let rules = profile.memory.experience();
    let mut values = Values::default();
    let fresh = BTreeSet::from([finding("moved")]);
    let first = values.settings(rules)?;
    assert_eq!(first.signal("a", 1.0), Some(0.8));
    assert_eq!(first.signal("c", 0.9), Some(0.9));
    let shape = first.restrict(Shape::All);
    assert!(matches!(shape,Shape::Shortlist{k,..} if k.get()==2));
    assert_eq!(first.restrict(Shape::FacingOnly), Shape::FacingOnly);
    let moves = values.adjust(rules, &fresh)?;
    assert_eq!(moves.len(), 4);
    assert_eq!((moves[0].from, moves[0].to), (200, 450));
    let mut replay = Values::default();
    assert_eq!(replay.adjust(rules, &fresh)?, moves);
    assert_eq!(replay, values);
    let after = values.settings(rules)?;
    assert_eq!(after.signal("a", 0.8), None);
    assert_eq!(after.signal("a", 1.0), Some(0.5));
    assert_eq!(after.restrict(shape), shape);
    assert_eq!(after.restrict(Shape::FacingOnly), Shape::FacingOnly);
    assert!(values.adjust(rules, &BTreeSet::new())?.is_empty());
    for _ in 0..8 {
        values.adjust(rules, &fresh)?;
    }
    assert!(values.adjust(rules, &fresh)?.is_empty());
    assert_eq!(values.value(&rules[0])?, 600);
    assert_eq!(values.value(&rules[1])?, 0);
    let invalid: Values = serde_json::from_value(json!({"threshold/a":601}))?;
    assert!(invalid.settings(rules).is_err());
    let dormant: Values = serde_json::from_value(json!({"threshold/a":600,"strength/c":200}))?;
    assert_eq!(dormant.settings(rules)?.signal("c", 0.9), Some(0.9));
    Ok(())
}

fn refuse(statement: &str, path: &str, value: Value, rule: &str) -> Result<()> {
    let mut mode = fixture()?;
    let Statement::Value(source) = mode.statements.get_mut(statement).unwrap() else {
        unreachable!()
    };
    *source.pointer_mut(path).unwrap() = value;
    let errors = mode.resolve(8).err().unwrap();
    assert!(
        errors
            .0
            .iter()
            .any(|err| err.statement == statement && err.rule == rule),
        "{errors}"
    );
    Ok(())
}

#[test]
fn synthetic_declarations_refuse_role_loss_cross_peer_effects_and_unbounded_signals() -> Result<()>
{
    let stage = "memory.development";
    refuse(
        stage,
        "/0/steps/0/effects/0/peer/role",
        json!("peer"),
        "runtime.role_coverage",
    )?;
    refuse(
        stage,
        "/1/subject/members",
        json!(["b", "a"]),
        "runtime.development",
    )?;
    refuse(
        stage,
        "/0/steps/0/when/finding/actor",
        json!("missing"),
        "runtime.development",
    )?;
    for (path, value) in [
        ("/0/steps/0/effects/2/id", json!("a")),
        ("/0/steps/0/effects/2/id", json!("missing")),
        ("/0/steps/0/effects/3/standing", json!("excluded")),
        ("/0/steps/0/effects/0/peer/name", json!("System")),
        (
            "/0/steps/0/effects/0",
            json!({"action":"divide","from":"b","peer":{"name":"fresh","role":"peer","instruction":"New"}}),
        ),
    ] {
        refuse(stage, path, value, "runtime.membership")?;
    }
    for (path, value) in [
        ("/0/changes/0/by", json!(0)),
        ("/0/changes/0/by", json!(-900)),
        ("/0/changes", json!([])),
        ("/0/initial", json!(800)),
        ("/0/field", json!({"kind":"budget"})),
        ("/1/field", json!({"kind":"threshold","part":"a"})),
        ("/1/changes/0/finding/code", json!("private prose")),
        ("/2/field/part", json!("absent")),
        ("/2/maximum", json!(1001)),
        ("/3/minimum", json!(0)),
        ("/3/maximum", json!(9)),
    ] {
        refuse("memory.experience", path, value, "runtime.experience")?;
    }
    Ok(())
}

#[test]
fn an_effect_requires_a_fresh_signal_even_under_the_original_finding_spelling() -> Result<()> {
    let mut mode = fixture()?;
    let Statement::Value(value) = mode.statements.get_mut("memory.development").unwrap() else {
        unreachable!()
    };
    value[0]["steps"][0]["when"]["kind"] = json!("finding");
    let profile = mode.resolve(8)?;
    let tracks = profile.memory.development();
    assert_eq!(kuru_core::development::standing_findings(tracks).count(), 0);
    assert!(kuru_core::development::fresh_findings(tracks).any(|f| f.code == "moved"));
    refuse(
        "memory.development",
        "/1/steps/0/when/kind",
        json!("finding"),
        "runtime.development",
    )
}
