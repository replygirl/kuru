use super::*;
use crate::{
    Mode, ModeProfile,
    declaration::{ModeDeclaration, Statement},
};
use serde_json::json;

fn sample() -> ModeDeclaration {
    let id = ModeProfile::builtin(Mode::Ifs).roles.seeds()[0].id.clone();
    let mut mode = ModeDeclaration::empty(Mode::Ifs);
    for (key, value) in [
        ("condition.scope", json!("shared")),
        (
            "condition.level",
            json!({
                "name":"load","minimum":-1.0,"maximum":1.0,"initial":0.0,
                "signals":{
                    "light":{"source":"surroundings","at_zero":-1.0,"at_one":1.0,"ambient":{"value":0.5,"confidence":0.25}},
                    "effort":{"source":"body","at_zero":-0.5,"at_one":1.0}
                },
                "zones":[{"name":"ordinary","from":-1.0},{"name":"quiet","from":0.5,"limit":2,"withhold":["message","remember"]}]
            }),
        ),
        (
            "condition.frames",
            json!({"initial":"compare","choices":{"compare":"Look for contrasts."},"disclosed":false,"revisable":false}),
        ),
        (
            "condition.pace",
            json!({(id):{"baseline":0.25,"rise":0.5,"recovery":0.25,"threshold":0.5,"buildup":0.25,"hold":{"at":1.0,"until_signal":"light"}}}),
        ),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    mode
}

#[test]
fn statements_keep_source_confidence_and_limits_separate() -> Result<()> {
    let mode = sample();
    let restored: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    assert_eq!(mode, restored);
    let profile = restored.resolve(24)?;
    let rules = &profile.conditions;
    assert_eq!(rules.scope, Scope::Shared);
    assert!(rules.has_inputs());
    let quantity = rules.quantity.as_ref().unwrap();
    let (level, zone, readings) = quantity.evaluate(&BTreeMap::new())?;
    assert_eq!((level, zone.name.as_str()), (0.0, "ordinary"));
    assert_eq!(readings.len(), 1);
    assert!(readings[0].ambient);
    let sample = Sample {
        value: 1.0,
        confidence: 0.5,
    };
    let (level, zone, readings) =
        quantity.evaluate(&BTreeMap::from([("effort".into(), sample)]))?;
    assert_eq!(level, 0.5);
    assert_eq!(zone.name, "quiet");
    assert_eq!(
        readings[0],
        Reading {
            name: "effort".into(),
            source: Source::Body,
            raw: 1.0,
            estimate: 1.0,
            confidence: 0.5,
            ambient: false
        }
    );
    assert_eq!(zone.restrict(Shape::All).limit(), Some(2));
    assert_eq!(zone.restrict(Shape::FacingOnly), Shape::FacingOnly);
    let one = Shape::Shortlist {
        k: NonZeroU16::MIN,
        scope: super::super::participation::Scope::Turn,
        returns: ReturnRule::Addressed,
        joins: Joins::None,
    };
    assert_eq!(zone.restrict(one), one);
    assert!(
        quantity
            .evaluate(&BTreeMap::from([("unknown".into(), sample)]))
            .is_err()
    );
    assert!(
        quantity
            .evaluate(&BTreeMap::from([(
                "effort".into(),
                Sample {
                    value: f64::NAN,
                    ..sample
                }
            )]))
            .is_err()
    );
    assert!(!rules.frames.as_ref().unwrap().disclosed);
    let mut mode = restored;
    mode.statements
        .insert("condition.pace".into(), Statement::None);
    mode.statements
        .insert("condition.level".into(), Statement::None);
    mode.statements
        .insert("condition.frames".into(), Statement::None);
    assert!(!mode.resolve(24)?.conditions.has_inputs());
    Ok(())
}

#[test]
fn refusals_name_the_invalid_statement_and_rule() {
    for (key, value, rule) in [
        (
            "condition.level",
            json!({"zones":[{"grant":["remember"]}]}),
            "runtime.restriction",
        ),
        (
            "condition.frames",
            json!({"initial":"other","choices":{},"disclosed":true,"revisable":true}),
            "runtime.condition",
        ),
        (
            "condition.pace",
            json!({"typo":{"baseline":0.1,"rise":0.1,"recovery":0.1,"threshold":0.5}}),
            "runtime.condition",
        ),
    ] {
        let mut mode = sample();
        mode.statements.insert(key.into(), Statement::Value(value));
        let errors = mode.resolve(24).err().unwrap();
        let fault = errors.0.iter().find(|e| e.statement == key).unwrap();
        assert_eq!(fault.rule, rule);
        if key == "condition.level" {
            assert!(fault.reason.contains("cannot grant"));
        }
    }
    let mut mode = sample();
    let Statement::Value(ref mut value) = *mode.statements.get_mut("condition.level").unwrap()
    else {
        unreachable!()
    };
    value["zones"][1]["from"] = json!(-1.0);
    assert!(
        mode.resolve(24)
            .err()
            .unwrap()
            .to_string()
            .contains("increasing bounds")
    );
    let mut mode = sample();
    let Statement::Value(ref mut value) = *mode.statements.get_mut("condition.level").unwrap()
    else {
        unreachable!()
    };
    value["signals"]["light"]["ambient"]["confidence"] = json!(1.1);
    assert!(
        mode.resolve(24)
            .err()
            .unwrap()
            .to_string()
            .contains("confidence")
    );
}

#[test]
fn tick_is_replayable_and_new_release_event_breaks_hold() -> Result<()> {
    let profile = sample().resolve(24)?;
    let pace = profile.conditions.pace.values().next().unwrap();
    let other = Pace {
        baseline: 0.0,
        rise: 0.125,
        recovery: 0.125,
        hold: None,
        ..pace.clone()
    };
    let run = |p: &Pace| {
        let mut prior = None;
        [
            (Some(1.0), false, 0),
            (None, true, 0),
            (Some(0.0), false, 0),
            (Some(0.0), false, 1),
            (None, false, 1),
        ]
        .map(|(input, skipped, release)| {
            let level = p.tick(prior, input, skipped, release);
            prior = Some(level);
            (level.value, level.held, p.audible(level))
        })
    };
    let ticks = run(pace);
    assert_eq!(ticks, run(pace));
    assert_eq!(ticks.map(|(v, _, _)| v), [0.75, 1.0, 1.0, 0.75, 0.5]);
    assert!(ticks[2].1 && !ticks[3].1);
    let ticks = run(&other);
    assert_eq!(ticks.map(|(v, _, _)| v), [0.125, 0.375, 0.25, 0.125, 0.0]);
    assert_eq!(ticks[0].2, None);
    Ok(())
}
