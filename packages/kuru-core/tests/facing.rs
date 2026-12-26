#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use anyhow::Result;
use kuru_core::{
    BackgroundAccess, Designation, FacingDecision, FacingDynamic, FacingInput, FacingPolicy,
    Handoffs, Mode, ModeProfile, SpeakerInputs, TurnOrder, Voice, WorkResults, WorkspaceTools,
    declaration::{ModeDeclaration, Statement},
    validate_facing,
};
use serde_json::json;
use std::{collections::BTreeSet, sync::Arc};

#[test]
fn work_eligibility_and_designation_round_trip_independently() -> Result<()> {
    let mut declaration = ModeDeclaration::empty(Mode::Ifs);
    let roster = declaration.resolve(32)?.roles.seeds();
    let role = &roster[0].role;
    let other = &roster.iter().find(|part| &part.role != role).unwrap().id;
    let designation = Designation {
        speaker: Voice::Role(role.clone()),
        fallback: Some(Voice::Id(other.clone())),
    };
    for (key, value) in [
        ("work.order", json!("direct")),
        ("work.results", json!("speaker")),
        ("work.background_results", json!("active_peers")),
        ("work.background_takeover", json!("initiator_only")),
        (
            "facing.eligible",
            json!({"only":[{"role":role},{"id":other}]}),
        ),
        ("facing.dynamic", json!({"designated":designation})),
    ] {
        declaration
            .statements
            .insert(key.into(), Statement::Value(value));
    }
    for key in ["work.workspace", "work.handoffs", "work.speaker_inputs"] {
        declaration.statements.insert(key.into(), Statement::None);
    }
    let mut contradictory = declaration.clone();
    contradictory
        .statements
        .insert("flow.contributions".into(), Statement::None);
    contradictory.statements.insert(
        "work.speaker_inputs".into(),
        Statement::Value(json!("all_contributions")),
    );
    assert!(contradictory.resolve(32).is_err());
    let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&declaration)?)?;
    let profile = decoded.resolve(32)?;
    profile.validate(32)?;
    assert_eq!(profile.work.order, TurnOrder::Direct);
    assert_eq!(profile.work.results, WorkResults::Speaker);
    assert_eq!(profile.work.workspace, WorkspaceTools::None);
    assert_eq!(profile.work.handoffs, Handoffs::None);
    assert_eq!(profile.work.speaker_inputs, SpeakerInputs::None);
    assert_eq!(
        profile.work.background_results,
        BackgroundAccess::ActivePeers
    );
    assert_eq!(
        profile.work.background_takeover,
        BackgroundAccess::InitiatorOnly
    );
    assert_eq!(profile.facing.designation(), Some(&designation));
    let order = profile.roles.authored_order();
    let live = order.iter().cloned().collect();
    let (chosen, cause) =
        designation.resolve(&roster, &profile.eligible, &live, &BTreeSet::new(), &order)?;
    assert_eq!(chosen, roster[0].id);
    assert!(cause.is_none());
    for (key, invalid) in [
        ("facing.eligible", json!({"only":[]})),
        ("facing.eligible", json!({"only":[{"role":role}]})),
        ("facing.eligible", json!({"only":[{"id":"missing"}]})),
        (
            "facing.dynamic",
            json!({"designated":{"speaker":{"role":"unknown"}}}),
        ),
        (
            "facing.dynamic",
            json!({"designated":{"speaker":{"id":other},"fallback":{"id":"missing"}}}),
        ),
        (
            "facing.dynamic",
            json!({"designated":{"speaker":{"role":role},"fallback":{"id":roster[0].id}}}),
        ),
        ("facing.dynamic", json!({"continuity":{"margin":1.1}})),
        (
            "facing.dynamic",
            json!({"continuity":{"margin":0.5,"veto":true}}),
        ),
        ("work.handoffs", json!({"mixed":{"parts":0,"workers":1}})),
        ("work.order", json!("appoint_supervisor")),
    ] {
        let mut bad = decoded.clone();
        bad.statements
            .insert(key.into(), Statement::Value(invalid.clone()));
        assert!(bad.resolve(32).is_err(), "{key} accepted {invalid}");
    }
    Ok(())
}

struct BadLabel;

impl FacingPolicy for BadLabel {
    fn public_id(&self) -> &'static str {
        "private name"
    }
    fn choose(&self, _: FacingInput<'_>) -> Result<FacingDecision> {
        unreachable!()
    }
}

#[test]
fn custom_dynamic_and_output_are_both_validated() {
    let mut profile = ModeProfile::builtin(Mode::Ifs);
    profile.facing = Arc::new(BadLabel);
    assert!(profile.validate(32).is_err());
    profile.facing = Arc::new(FacingDynamic::Continuity { margin: f64::NAN });
    assert!(profile.validate(32).is_err());
    let live = BTreeSet::from(["actor".into()]);
    for invalid in [
        "",
        "!",
        "first line\nsecond",
        "9digit",
        "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    ] {
        let decision = FacingDecision {
            speaker: "actor".into(),
            reason: "private reason",
            public_rule: invalid,
        };
        assert!(validate_facing(&decision, &live).is_err());
    }
}
