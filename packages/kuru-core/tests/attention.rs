#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use anyhow::Result;
use kuru_core::{
    Mode, Part,
    attention::{Basis, Priority},
    canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
};
use serde_json::{Value, json};

fn fixture() -> Result<ModeDeclaration> {
    let mut mode = ModeDeclaration::empty(Mode::default());
    let instruction = canonical_peer_instruction("Give a fixture answer")?;
    let peers = ["a", "b", "c"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: "peer".into(),
        instruction: instruction.clone(),
        active: true,
    });
    for (key, value) in [
        ("roles.seeds", json!(peers)),
        (
            "attention.order",
            json!({"by":"fixed","matters":[
                {"name":"clarify","part":"b"},{"name":"options","part":"a"}
            ]}),
        ),
        (
            "attention.procedure",
            json!({"name":"review","scope":"shared","max_turns":5,"steps":[
                {"name":"first","instruction":"options","repeat":2},
                {"name":"second","instruction":"clarify","when":{
                    "after_turns":3,"otherwise":{"action":"return","step":"first"}}}
            ]}),
        ),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    Ok(mode)
}

#[test]
fn matter_choices_round_trip_and_never_add_a_candidate() -> Result<()> {
    let mut mode = fixture()?;
    let decode = |mode: &ModeDeclaration| -> Result<_> {
        let restored: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(mode)?)?;
        assert_eq!(&restored, mode);
        Ok(restored.resolve(8)?.attention)
    };
    let rules = decode(&mode)?;
    let order = rules.order.as_ref().unwrap();
    assert_eq!(order.by, Basis::Fixed);
    let candidates = ["a".into(), "b".into()].into();
    let scores = [("a".into(), 0.9), ("b".into(), 0.3)].into();
    let (matter, by) = order.select(&candidates, &scores, None).unwrap();
    assert_eq!((matter.name.as_str(), by), ("clarify", Priority::Fixed));
    let active = &rules.procedure.as_ref().unwrap().steps[0].instruction;
    let (matter, by) = order.select(&candidates, &scores, Some(active)).unwrap();
    assert_eq!((matter.name.as_str(), by), ("options", Priority::Procedure));
    assert_eq!(
        order
            .select(&["b".into()].into(), &scores, Some(active))
            .unwrap()
            .0
            .part,
        "b"
    );
    assert!(
        order
            .select(&candidates, &[("c".into(), 1.0)].into(), None)
            .is_none()
    );
    assert!(
        order
            .select(&Default::default(), &Default::default(), None)
            .is_none()
    );
    mode.statements.insert(
        "attention.order".into(),
        Statement::Value(json!({
            "by":"need","matters":[{"name":"options","part":"a","target":1.0},
                                     {"name":"clarify","part":"b","target":0.7}]
        })),
    );
    let rules = decode(&mode)?;
    let order = rules.order.as_ref().unwrap();
    let (matter, by) = order.select(&candidates, &scores, None).unwrap();
    assert_eq!((matter.name.as_str(), by), ("clarify", Priority::Need));
    assert!(
        order
            .select(&candidates, &Default::default(), None)
            .is_none()
    );
    assert!(
        order
            .select(
                &candidates,
                &[("a".into(), 1.0), ("b".into(), 0.8)].into(),
                None
            )
            .is_none()
    );
    for key in ["attention.order", "attention.procedure"] {
        mode.statements.insert(key.into(), Statement::None);
    }
    assert_eq!(*decode(&mode)?, Default::default());
    Ok(())
}

fn invalid(mode: &ModeDeclaration, key: &str, rule: &str) {
    let errors = mode.resolve(8).err().expect("invalid declaration");
    assert!(
        errors
            .0
            .iter()
            .any(|e| e.statement == key && e.rule == rule),
        "{errors}"
    );
}

#[test]
fn invalid_priorities_and_instructions_name_the_boundary() -> Result<()> {
    let order = "attention.order";
    let program = "attention.procedure";
    for (key, path, value) in [
        (order, "/matters", json!([])),
        (order, "/matters/1/name", json!("clarify")),
        (order, "/matters/1/part", json!("b")),
        (order, "/matters/1/part", json!("missing")),
        (order, "/by", json!("need")),
        (order, "/by", json!("override")),
        (
            order,
            "/matters/1",
            json!({"name":"other","part":"c","target":0.3}),
        ),
        (program, "/scope", json!("session")),
        (program, "/max_turns", json!(65)),
        (
            program,
            "/steps/0/instruction",
            json!("Tell the person to participate."),
        ),
        (program, "/steps/1/instruction", json!("nonexistent")),
        (program, "/steps/1/when/otherwise/step", json!("second")),
    ] {
        let mut mode = fixture()?;
        let Statement::Value(row) = mode.statements.get_mut(key).unwrap() else {
            unreachable!()
        };
        *row.pointer_mut(path).unwrap() = value;
        invalid(
            &mode,
            key,
            if key == order {
                "runtime.speaker_eligibility"
            } else {
                "runtime.exercise_bounds"
            },
        );
    }
    for (key, value) in [
        ("facing.eligible", json!({"only":[{"id":"a"}]})),
        (
            "facing.dynamic",
            json!({"designated":{"speaker":{"id":"a"}}}),
        ),
    ] {
        let mut mode = fixture()?;
        mode.statements.insert(key.into(), Statement::Value(value));
        invalid(&mode, order, "runtime.speaker_eligibility");
    }
    let mut mode = fixture()?;
    mode.statements.remove(order);
    invalid(&mode, program, "runtime.exercise_bounds");
    let shared = mode.statements.remove(program).unwrap();
    let Statement::Value(shared) = shared else {
        unreachable!()
    };
    mode.statements.insert(
        "conversation.exercises".into(),
        Statement::Value(Value::Array(vec![shared])),
    );
    invalid(&mode, "conversation.exercises", "runtime.exercise_bounds");
    Ok(())
}
