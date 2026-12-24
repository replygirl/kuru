use anyhow::Result;
use kuru_core::{
    Mode, Relationship, RelationshipKind,
    declaration::{ModeDeclaration, Statement},
    interaction::{Check, Conflict, ConflictRule, Ending, Terms},
};
use serde_json::{Value, json};

fn rule(kind: &str) -> Result<ConflictRule> {
    Ok(serde_json::from_value(json!({
        "matter":"decision","scope":"session","endings":["agreement"],"terms":kind
    }))?)
}

fn relation() -> Result<Relationship> {
    Relationship::new(RelationshipKind::Polarization, vec!["a".into(), "b".into()])
}

#[test]
fn an_optional_term_shape_has_no_default_shortcut() -> Result<()> {
    let mut mode = ModeDeclaration::reference(Mode::Freudian);
    for shape in ["condition", "compromise", "tested_alternative"] {
        let conflict = rule(shape)?;
        mode.statements.insert(
            "peering.relationships".into(),
            Statement::Value(json!({"polarization":{"conflict":conflict}})),
        );
        let profile =
            serde_json::from_str::<ModeDeclaration>(&serde_json::to_string(&mode)?)?.resolve(16)?;
        assert_eq!(
            profile
                .peering
                .edges()
                .rule(RelationshipKind::Polarization)?
                .conflict
                .as_ref(),
            Some(&conflict)
        );
    }
    for (kind, endings) in [
        ("unknown", json!(["agreement"])),
        ("condition", json!([])),
        ("compromise", json!(["agreement", "limit"])),
    ] {
        mode.statements.insert("peering.relationships".into(),Statement::Value(json!({
            "polarization":{"conflict":{"matter":"open","scope":"session","endings":endings,"terms":kind}}
        })));
        assert!(
            mode.resolve(16)
                .err()
                .unwrap()
                .0
                .iter()
                .any(|e| e.statement == "peering.relationships")
        );
    }
    let earlier = json!({"matter":"decision","scope":"session","endings":["agreement"]});
    let old: ConflictRule = serde_json::from_value(earlier.clone())?;
    assert_eq!(serde_json::to_value(&old)?, earlier);
    let mut state = Conflict::open(&old, &relation()?, "a")?;
    state.act(&old, "a", Ending::Agreement)?;
    state.act(&old, "b", Ending::Agreement)?;
    assert!(serde_json::to_value(&state)?.get("votes").is_none());
    assert!(state.settlement().is_none());
    state.validate(&old, &relation()?)
}

#[test]
fn members_revise_only_their_own_offer_and_cannot_substitute_an_empty_vote() -> Result<()> {
    let rule = rule("compromise")?;
    let group = relation()?;
    let mut state = Conflict::open(&rule, &group, "a")?;
    let offer = |open: &str| Terms::Compromise {
        aim: "Meet the promise".into(),
        limit: "Preserve data".into(),
        open: open.into(),
    };
    let terms = offer("What changed?");
    for invalid in [
        offer(""),
        offer("x\ny"),
        offer(&"é".repeat(129)),
        Terms::Condition {
            condition: "first".into(),
        },
    ] {
        assert!(state.endorse(&rule, "a", invalid, None).is_err());
    }
    assert!(state.act(&rule, "a", Ending::Agreement).is_err());
    assert!(state.endorse(&rule, "c", terms.clone(), None).is_err());
    assert!(
        state
            .endorse(&rule, "a", terms.clone(), Some(Check::Shell))
            .is_err()
    );
    state.endorse(&rule, "a", offer("Keep this private"), None)?;
    state.endorse(&rule, "b", terms.clone(), None)?;
    assert!(state.ending().is_none());
    let stored = serde_json::to_string(&state)?;
    assert!(!stored.contains("Keep this private"));
    let mut resumed: Conflict = serde_json::from_str(&stored)?;
    resumed.validate(&rule, &group)?;
    resumed.endorse(&rule, "a", terms.clone(), None)?;
    assert_eq!(resumed.settlement().unwrap().terms, terms);
    assert_eq!(resumed.ending(), Some(Ending::Agreement));
    assert!(resumed.endorse(&rule, "b", offer("reopen"), None).is_err());
    resumed.validate(&rule, &group)?;
    let mut omitted = serde_json::to_value(&resumed)?;
    omitted["votes"]["settled"] = Value::Null;
    omitted["ended"] = Value::Null;
    assert!(
        serde_json::from_value::<Conflict>(omitted)?
            .validate(&rule, &group)
            .is_err()
    );
    Ok(())
}

#[test]
fn a_tested_alternative_requires_an_observation_and_consistent_record() -> Result<()> {
    let group = relation()?;
    let rule = rule("tested_alternative")?;
    let terms = Terms::TestedAlternative {
        alternative: "Try a flag".into(),
        check: "Confirm the flag exists".into(),
    };
    let mut state = Conflict::open(&rule, &group, "a")?;
    assert!(
        state
            .endorse(&rule, "a", terms.clone(), Some(Check::FileRead))
            .is_err()
    );
    for id in ["a", "b"] {
        state.endorse(&rule, id, terms.clone(), None)?;
    }
    assert!(state.ending().is_none());
    state.validate(&rule, &group)?;
    state.endorse(&rule, "a", terms, Some(Check::FileRead))?;
    assert_eq!(state.settlement().unwrap().observed, Some(Check::FileRead));
    state.validate(&rule, &group)?;
    for (field, replacement) in [
        ("/votes/offers/b", json!("0".repeat(64))),
        ("/votes/offers/a", json!("bad")),
        ("/votes/settled/terms/check", json!("other")),
        ("/votes/settled/observed", Value::Null),
        ("/votes/settled/confirmed_by", json!("outside")),
        ("/votes/kind", json!("condition")),
        ("/ended", Value::Null),
    ] {
        let mut row = serde_json::to_value(&state)?;
        *row.pointer_mut(field).unwrap() = replacement;
        assert!(
            serde_json::from_value::<Conflict>(row)?
                .validate(&rule, &group)
                .is_err(),
            "{field}"
        );
    }
    Ok(())
}
