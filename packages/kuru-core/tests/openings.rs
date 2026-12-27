use anyhow::Result;
use kuru_core::{
    ActivationSource, DirectionPriority, Mode, ModeProfile, SpeakerPassing,
    declaration::{ModeDeclaration, Statement},
    opening::Invitation,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn set(profile: &mut ModeDeclaration, key: &str, value: Value) {
    profile
        .statements
        .insert(key.into(), Statement::Value(value));
}

#[test]
fn reference_profiles_keep_all_identifiers_and_choices() -> Result<()> {
    for mode in Mode::ALL {
        let reference = ModeDeclaration::reference(mode);
        let explicit = reference.resolve(32)?;
        let implicit = ModeDeclaration::empty(mode).resolve(32)?;
        let current = ModeProfile::builtin(mode);
        assert_eq!(explicit.activation, implicit.activation);
        assert_eq!(explicit.flow.participation(), implicit.flow.participation());
        for reference in [&explicit, &implicit] {
            assert_eq!(reference.roles.seeds(), current.roles.seeds());
            assert_eq!(reference.facing.public_id(), current.facing.public_id());
            assert!(reference.roles.registers().is_empty());
            assert!(reference.flow.opening().is_none());
        }
        assert_ne!(explicit.version([5; 32]), current.version([5; 32]));
    }
    Ok(())
}

#[test]
fn authored_openings_are_ordered_bounded_and_round_trip() -> Result<()> {
    let mut mode = ModeDeclaration::reference(Mode::Freudian);
    let reference = mode.resolve(16)?;
    let ids = reference.roles.authored_order();
    let choices = [
        (
            "roles.registers",
            json!({&ids[0]:"Ask for an observation."}),
        ),
        (
            "flow.opening",
            json!({
                "direct_address":true,
                "first":[ids[0],ids[2]],
                "cues":[
                    {"phrases":["blocked","slow down"],"invite":[ids[2],ids[1]]},
                    {"phrases":["act","check!"],"invite":[ids[1]],"direct":true}
                ]
            }),
        ),
        ("facing.source", json!("bid")),
        ("facing.precedence", json!("target_then_bids")),
        ("facing.passing", json!("before_text")),
    ];
    let mut previous = reference.version([5; 32]);
    for (key, value) in choices {
        set(&mut mode, key, value);
        let current = mode.resolve(16)?.version([5; 32]);
        assert_ne!(previous.profile_sha256, current.profile_sha256, "{key}");
        assert_eq!(previous.prompts_sha256, current.prompts_sha256);
        previous = current;
    }
    let saved: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    let current = saved.resolve(16)?;
    assert_eq!(current.version([5; 32]), previous);
    assert_eq!(
        current.activation.precedence,
        DirectionPriority::TargetThenBids
    );
    assert_eq!(current.activation.source, ActivationSource::Bid);
    assert_eq!(current.activation.passing, SpeakerPassing::BeforeText);
    assert_eq!(
        current.roles.registers()[&ids[0]],
        "Ask for an observation."
    );
    let rules = current.flow.opening().unwrap();
    assert!(rules.invite("check", false, false).direct);
    assert!(rules.invite("  check ?! ", false, false).direct);
    assert!(
        !rules
            .invite("check the data and explain", false, false)
            .direct
    );
    assert!(!rules.invite("Do not act!", false, false).direct);
    assert_eq!(
        rules.invite(&("blocked ".repeat(513)), false, false),
        Invitation::default()
    );
    assert_eq!(
        rules.invite("Check. BLOCKED!", false, false),
        Invitation {
            preferred: &[ids[2].clone(), ids[1].clone()],
            direct: false
        }
    );
    assert_eq!(
        rules.invite("slow down", false, true).preferred,
        &[ids[2].clone(), ids[1].clone()]
    );
    assert_eq!(
        rules.invite("CHECK?", false, true),
        Invitation {
            preferred: &ids[1..2],
            direct: true
        }
    );
    assert_eq!(
        rules
            .invite("fact re_check checkup acté éact", false, true)
            .preferred,
        rules.first
    );
    assert_eq!(
        rules.invite("fact re_check checkup acté éact", false, false),
        Invitation::default()
    );
    assert_eq!(
        rules.invite("act", true, true),
        Invitation {
            preferred: &[],
            direct: true
        }
    );
    Ok(())
}

#[test]
fn invalid_or_positional_authority_is_refused_before_dispatch() -> Result<()> {
    let initial = ModeDeclaration::reference(Mode::Freudian);
    let a = initial.resolve(16)?.roles.authored_order().remove(0);
    for (key, value) in [
        ("roles.registers", json!({"outsider":"inspect"})),
        ("roles.registers", json!({&a:""})),
        ("roles.registers", json!({&a:"with\ncontrol"})),
        ("roles.registers", json!({&a:"é".repeat(385)})),
        ("flow.opening", json!({"first":[a,a]})),
        ("flow.opening", json!({"first":["missing"]})),
        ("flow.opening", json!({"speaker":"a"})),
        ("flow.opening", json!([true])),
        ("flow.opening", json!({"cues":[[["act"],[a],true]]})),
        (
            "flow.opening",
            json!({"cues":[{"phrases":["check"],"invite":[]}]}),
        ),
        (
            "flow.opening",
            json!({"cues":[{"phrases":["act","ACT"],"invite":[a]}]}),
        ),
        (
            "flow.opening",
            json!({"cues":[{"phrases":["check!"],"invite":[a],"direct":true},{"phrases":["CHECK ?"],"invite":[a],"direct":true}]}),
        ),
        (
            "flow.opening",
            json!({"cues":[{"phrases":["***"],"invite":[a]}]}),
        ),
        (
            "flow.opening",
            json!({"cues":[{"phrases":[],"invite":[a]}]}),
        ),
        (
            "flow.opening",
            json!({"cues":[{"phrases":["a".repeat(65)],"invite":[a]}]}),
        ),
        (
            "flow.opening",
            json!({"cues":vec![json!({"phrases":["act"],"invite":[a]});17]}),
        ),
        (
            "flow.opening",
            json!({"cues":[{"phrases":["act"],"authority":"all","invite":[a]}]}),
        ),
        ("facing.source", json!("remembered_activation")),
        ("facing.precedence", json!("supervise")),
        ("facing.passing", json!("until_agreement")),
    ] {
        let mut changed = initial.clone();
        set(&mut changed, key, value);
        let err = changed
            .resolve(16)
            .err()
            .expect("invalid choice must be refused");
        assert!(
            err.0
                .iter()
                .any(|refusal| refusal.statement == key && !refusal.rule.is_empty()),
            "{key}: {err}"
        );
    }
    Ok(())
}

#[test]
fn focus_can_break_only_a_tie_at_the_fresh_maximum() {
    let precedence = DirectionPriority::TargetThenBids;
    let focus = Some(("b", 1usize));
    for (scores, retained) in [
        (vec![], false),
        (vec![("a", 0.0)], false),
        (vec![("b", 0.0)], false),
        (vec![("a", 0.2), ("b", 0.9)], false),
        (vec![("a", 0.8), ("b", 0.1), ("c", 0.1)], false),
        (vec![("a", 0.8), ("b", 0.8)], true),
        (vec![("a", 0.0), ("b", 0.0)], true),
    ] {
        let values = scores
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(
            precedence.applicable(None, focus, &values),
            (None, if retained { focus } else { None })
        );
        assert_eq!(
            precedence.applicable(Some("c"), focus, &values),
            (Some("c"), None)
        );
    }
}

#[test]
fn a_request_or_observation_can_weight_a_current_bid_but_never_supply_it() -> Result<()> {
    use kuru_core::{opening::Observation, participation::Shape};
    let mut mode = ModeDeclaration::reference(Mode::Freudian);
    let ids = mode.resolve(16)?.roles.authored_order();
    let (a, b, c) = (&ids[0], &ids[1], &ids[2]);
    set(
        &mut mode,
        "flow.opening",
        json!({"cues":[
            {"phrases":["slow down"],"invite":[a,c],"weights":{b:25}},
            {"observed":"blocked","invite":[c],"weights":{a:75}},
            {"observed":"checked","weights":{c:10}}
        ]}),
    );
    let profile = mode.resolve(16)?;
    let rule = profile.flow.opening().unwrap();
    let again =
        serde_json::from_slice::<ModeDeclaration>(&serde_json::to_vec(&mode)?)?.resolve(16)?;
    assert_eq!(again.flow.opening(), Some(rule));
    assert_eq!(rule.plan("slow down", true, false).1, None);
    assert_eq!(rule.plan("Please slow down.", false, false).1, Some(0));
    assert_eq!(rule.after(Observation::Blocked), Some(1));
    assert_eq!(rule.after(Observation::Checked), Some(2));
    assert_eq!(rule.cues[0].weighted_bid(b, 0.8), 0.2);
    assert_eq!(rule.cues[1].weighted_bid(a, 0.0), 0.0);
    assert_eq!(rule.cues[2].weighted_bid(a, 0.9), 0.9);
    for joins in ["none", "mail", "relationship", "both", "all"] {
        let shape: Shape = serde_json::from_value(
            json!({"shortlist":{"k":2,"scope":"initial","returns":"addressed","joins":joins}}),
        )?;
        assert_eq!(shape.admits_observation(), joins == "all");
        assert_eq!(
            shape.admits_mail(),
            matches!(joins, "mail" | "both" | "all")
        );
        assert_eq!(
            shape.admits_relationship(),
            matches!(joins, "relationship" | "both" | "all")
        );
    }
    for cues in [
        json!([{"observed":"blocked","weights":{a:0}}]),
        json!([{"observed":"blocked","weights":{a:101}}]),
        json!([{"observed":"blocked","weights":{"outsider":1}}]),
        json!([{"observed":"blocked","weights":{b:0.5}}]),
        json!([{"observed":"blocked","invite":[a,b]}]),
        json!([{"observed":"blocked"}]),
        json!([{"observed":"blocked","direct":true,"invite":[a]}]),
        json!([{"observed":"blocked","phrases":["fail"],"invite":[a]}]),
        json!([{"observed":"checked","invite":[a]},{"observed":"checked","invite":[b]}]),
        json!([{"observed":"predicted","invite":[a]}]),
    ] {
        set(&mut mode, "flow.opening", json!({"cues":cues}));
        assert!(mode.resolve(16).is_err(), "{cues}");
    }
    Ok(())
}

#[test]
fn directed_questions_require_active_roles_and_drafting_opportunity() -> Result<()> {
    let mut mode = ModeDeclaration::reference(Mode::Freudian);
    let reference = mode.resolve(16)?;
    let role = reference.roles.seeds()[0].role.clone();
    let valid = json!({"responders":{"evidence":role}});
    let key = "flow.opening";
    for bad in [
        Value::Null,
        json!({}),
        json!({"responders":{}}),
        json!({"responders":{"check":"unknown"}}),
        json!({"responders":{"Not a kind":role}}),
        json!({"responders":{"a".repeat(33):role}}),
        json!({"responders":{"evidence":role},"rounds":1}),
        json!({"responders":{"evidence":role},"repair":1}),
        json!([{"evidence":role},true]),
        json!({"responders": (0..17).map(|i|(format!("kind-{i}"),&role)).collect::<BTreeMap<_,_>>()}),
    ] {
        set(&mut mode, key, json!({"exchange":bad}));
        assert!(mode.resolve(16).is_err(), "{bad}");
    }
    set(&mut mode, key, json!({"exchange":valid}));
    let ordinary = mode.resolve(16)?;
    let policy = ordinary.flow.opening().unwrap().exchange.as_ref().unwrap();
    assert!(!policy.repair);
    assert_eq!(policy.responders["evidence"], role);
    let changed = json!({"exchange":{"responders":{"evidence":role},"repair":true}});
    set(&mut mode, key, changed.clone());
    let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    let current = decoded.resolve(16)?;
    assert_ne!(ordinary.version([0; 32]), current.version([0; 32]));
    assert_eq!(
        serde_json::to_value(current.flow.opening().unwrap())?["exchange"],
        changed["exchange"]
    );
    for (field, value) in [
        ("work.order", json!("direct")),
        ("flow.participation", json!({"shape":"facing_only"})),
    ] {
        let mut invalid = mode.clone();
        set(&mut invalid, field, value);
        assert!(
            invalid
                .resolve(16)
                .err()
                .unwrap()
                .0
                .iter()
                .any(|r| r.statement == key)
        );
    }
    Ok(())
}
