#![cfg(test)]

use anyhow::Result;
use kuru_core::{
    Mode, ModeProfile,
    declaration::{ModeDeclaration, Statement},
};
use serde_json::{Value, json};

const KEY: &str = "conversation.exercises";

fn declaration(value: Value) -> ModeDeclaration {
    let mut declaration = ModeDeclaration::builtin(Mode::Ifs);
    declaration
        .statements
        .insert(KEY.into(), Statement::Value(value));
    declaration
}

fn program() -> Value {
    json!([{
        "scope":"session", "name":"test", "max_turns":6,
        "steps":[
            {"name":"first","instruction":"A","repeat":2},
            {"name":"optional","instruction":"B","when":{"after_turns":3,"otherwise":{"action":"skip"}}},
            {"name":"last","instruction":"C","when":{"after_turns":4,"otherwise":{"action":"return","step":"first"}}}
        ]
    }])
}

#[test]
fn voluntary_exercises_are_empty_by_default_and_survive_a_round_trip() -> Result<()> {
    for mode in Mode::ALL {
        assert!(ModeProfile::builtin(mode).exercises.is_empty());
        let mut empty = ModeDeclaration::empty(mode);
        let profile = empty.resolve(32)?;
        assert!(profile.exercises.is_empty());
        assert_eq!(profile.inspection.defaults[KEY].source, "no_exercises");
        empty.statements.insert(KEY.into(), Statement::None);
        assert!(empty.resolve(32)?.exercises.is_empty());
    }
    let declared = declaration(program());
    let restored: ModeDeclaration = serde_json::from_str(&serde_json::to_string(&declared)?)?;
    let exercises = restored.resolve(32)?.exercises;
    assert_eq!(exercises.len(), 1);
    assert_eq!(serde_json::to_value(exercises.as_ref())?, program());
    Ok(())
}

fn refused(value: Value, reason: &str) {
    let error = declaration(value)
        .resolve(32)
        .err()
        .expect("invalid declaration");
    assert!(
        error.0.iter().any(|failure| failure.statement == KEY
            && (failure.rule == "declaration.value" || failure.rule == "runtime.exercise_bounds")
            && failure.reason.contains(reason)),
        "{error:?}"
    );
}

#[test]
fn exercises_refuse_invalid_transitions_bounds_and_roles() {
    for (path, value, reason) in [
        ("/0/name", json!("exit"), "distinct exercise"),
        ("/0/scope", json!("project"), "unsupported"),
        ("/0/max_turns", json!(0), "turn limit"),
        ("/0/max_turns", json!(65), "turn limit"),
        ("/0/steps", json!([]), "1–32"),
        ("/0/steps/0/repeat", json!(0), "repeat"),
        ("/0/steps/0/instruction", json!(" "), "instruction"),
        (
            "/0/steps/0/instruction",
            json!("x".repeat(2049)),
            "instruction",
        ),
        ("/0/steps/0/instruction", json!("x\u{1b}"), "instruction"),
        ("/0/steps/2/name", json!("first"), "distinct step"),
        ("/0/steps/2/when/after_turns", json!(0), "1–64 turns"),
        (
            "/0/steps/2/when/otherwise/step",
            json!("optional"),
            "unconditional",
        ),
        (
            "/0/steps/2/when/otherwise/step",
            json!("last"),
            "unconditional",
        ),
        (
            "/0/steps/2/when/otherwise/step",
            json!("absent"),
            "unconditional",
        ),
        (
            "/0/steps/1/when/otherwise",
            json!({"action":"return","step":"last"}),
            "unconditional",
        ),
    ] {
        let mut invalid = program();
        *invalid.pointer_mut(path).unwrap() = value;
        refused(invalid, reason);
    }
    let mut invalid = program();
    invalid[0]["steps"][0]["when"] = invalid[0]["steps"][1]["when"].clone();
    refused(invalid, "first step");
    let mut invalid = program();
    invalid[0]["steps"][0]["speaker"] = json!("leader");
    refused(invalid, "unsupported");
    let one = program()[0].clone();
    refused(json!([one, one]), "distinct exercise");
    refused(json!(vec![one; 17]), "16 exercises");
    let many: Vec<_> = (0..15)
        .map(|index| {
            let mut exercise = program()[0].clone();
            exercise["name"] = json!(format!("test-{index}"));
            for step in exercise["steps"].as_array_mut().unwrap() {
                step["instruction"] = json!("x".repeat(2048));
            }
            exercise
        })
        .collect();
    refused(json!(many), "64 KiB");
}
