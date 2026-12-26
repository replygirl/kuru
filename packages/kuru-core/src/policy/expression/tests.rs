use super::*;
use crate::{
    Mode, ModeProfile,
    declaration::{ModeDeclaration, Statement},
};
use serde_json::{Value, json};

fn declared(influence: Value, voice: Value) -> (ModeDeclaration, Vec<String>) {
    let mut mode = ModeDeclaration::empty(Mode::Freudian);
    let mut parts = ModeProfile::builtin(Mode::Freudian).roles.seeds();
    let ids = parts.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    parts[2].instruction.clear();
    for (key, value) in [
        ("roles.seeds", json!(parts)),
        (
            "units.kinds",
            json!({(ids[2].clone()):{
                "kind":"drive","effect":{"raise":ids[0]},"degree":0.85
            }}),
        ),
        ("expression.influences", json!({(ids[2].clone()):influence})),
        ("expression.voices", json!({(ids[0].clone()):voice})),
        (
            "expression.faces",
            json!({(ids[0].clone()):{
                "name":"calm","concealment":0.75,"outward":0.125,"initial":"worn"
            }}),
        ),
        ("expression.observer", json!("process")),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    (mode, ids)
}

#[test]
fn expressions_preserve_attribution_and_reuse_one_effect() -> Result<()> {
    let (_, ids) = declared(json!({}), json!({}));
    let labels = [
        json!({"kind":"pressure"}),
        json!({"kind":"image","description":"A closed gate"}),
        json!({"kind":"disturbance"}),
        json!({"kind":"mood"}),
        json!({"kind":"inhibition"}),
    ];
    let ways = [
        Voice::Whole {},
        Voice::OnBehalf { of: ids[1].clone() },
        Voice::WhenAddressed {},
        Voice::Group {
            members: ids[..2].to_vec(),
        },
        Voice::Exchange {
            with: ids[1].clone(),
        },
    ];
    for (influence, voice) in labels.into_iter().zip(ways) {
        let (source, _) = declared(influence.clone(), serde_json::to_value(&voice)?);
        let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&source)?)?;
        assert_eq!(decoded, source);
        let mode = decoded.resolve(16)?;
        assert_eq!(mode.expression.voices[&ids[0]], voice);
        assert_eq!(
            serde_json::to_value(&mode.expression.influences[&ids[2]])?,
            influence
        );
        assert_eq!(mode.expression.observer, Some(View::Process));
        assert_eq!(mode.expression.faces[&ids[0]].concealment, 0.75);
        assert_eq!(
            mode.units
                .activation(&ids[0], Some(0.1), &mode.roles.seeds()),
            Some(0.85)
        );
        assert!(voice.label(&ids[0]).contains(&ids[0]));
        assert!(!voice.cue().is_empty());
        assert_eq!(voice.resolve(true), voice);
    }
    assert_eq!(Voice::WhenAddressed {}.resolve(false), Voice::Whole {});
    Ok(())
}

#[test]
fn refusing_a_hidden_driver_names_the_statement_and_runtime_rule() {
    let (mode, _) = declared(
        json!({"kind":"mood","visible_to_user":false}),
        json!({"as":"whole"}),
    );
    let errors = mode.resolve(16).err().unwrap();
    assert!(
        errors
            .0
            .iter()
            .any(|e| e.statement == "expression.influences"
                && e.rule == "runtime.public_drivers"
                && e.reason.contains("visible to the person"))
    );
}

#[test]
fn an_exchange_needs_a_second_speaker_who_may_speak() {
    let (mut mode, ids) = declared(json!({"kind":"pressure"}), json!({"as":"whole"}));
    mode.statements.insert(
        "facing.eligible".into(),
        Statement::Value(json!({"only":[{"id":ids[0]}]})),
    );
    assert!(mode.resolve(16).is_ok());
    mode.statements.insert(
        "expression.voices".into(),
        Statement::Value(json!({(ids[0].clone()):{"as":"exchange","with":ids[1]}})),
    );
    let problems = mode.resolve(16).err().unwrap();
    assert!(
        problems
            .0
            .iter()
            .any(|e| e.statement == "expression.voices" && e.rule == "runtime.public_drivers"),
        "{problems:?}"
    );
}

#[test]
fn invalid_expression_never_converts_a_silent_unit_into_a_voice() {
    let (mode, ids) = declared(json!({"kind":"pressure"}), json!({"as":"whole"}));
    for (name, value) in [
        (
            "influences",
            json!({(ids[0].clone()):{"kind":"inhibition"}}),
        ),
        (
            "influences",
            json!({(ids[2].clone()):{"kind":"image","description":"\n"}}),
        ),
        (
            "voices",
            json!({(ids[0].clone()):{"as":"exchange","with":ids[2]}}),
        ),
        (
            "voices",
            json!({(ids[1].clone()):{"as":"group","members":[ids[0],ids[0]]}}),
        ),
        (
            "faces",
            json!({(ids[1].clone()):{"name":"cover","concealment":2.0,"outward":0.0}}),
        ),
        ("observer", json!({"grant":"remember"})),
    ] {
        let mut invalid = mode.clone();
        let key = format!("expression.{name}");
        invalid
            .statements
            .insert(key.clone(), Statement::Value(value));
        let problems = invalid.resolve(16).err().unwrap();
        assert!(
            problems
                .0
                .iter()
                .any(|e| e.statement == key && e.rule == "runtime.public_drivers")
        );
    }
}
