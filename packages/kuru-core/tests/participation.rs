#![cfg(test)]

use anyhow::Result;
use kuru_core::{
    ActivationFade, ActivationPolicy, Mode, ModeProfile, ModelPreference, PriorActivation,
    TurnOrder,
    declaration::{ModeDeclaration, Statement},
    participation::{Change, Joins, Participation, Reason, ReturnRule, Scope, Selection, Shape},
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn shortlist(k: u16) -> Shape {
    Shape::Shortlist {
        k: k.try_into().unwrap(),
        scope: Scope::Turn,
        returns: ReturnRule::After(2.try_into().unwrap()),
        joins: Joins::Both,
    }
}

#[test]
fn profiles_preserve_work_order_and_only_switch_on_the_declared_input() -> Result<()> {
    let key = "flow.participation";
    for mode in Mode::ALL {
        assert!(
            ModeDeclaration::reference(mode)
                .resolve(32)?
                .flow
                .participation()
                .is_none()
        );
        let profile = ModeProfile::builtin(mode);
        let expected = match mode {
            Mode::Ifs => Some((3, Joins::Both)),
            Mode::Polyvagal => Some((2, Joins::All)),
            Mode::Jungian | Mode::Transactional | Mode::Dialogical => Some((2, Joins::Both)),
            Mode::Freudian | Mode::Authored(_) => None,
        };
        if let Some((count, joins)) = expected {
            assert_eq!(
                profile.flow.participation(),
                Some(&Participation {
                    shape: Shape::Shortlist {
                        k: count.try_into()?,
                        scope: Scope::Initial,
                        returns: ReturnRule::After(1.try_into()?),
                        joins
                    },
                    change: None
                })
            );
        } else {
            assert!(profile.flow.participation().is_none());
        }
    }
    let mut declaration = ModeDeclaration::empty(Mode::Freudian);
    assert_eq!(
        declaration.resolve(32)?.inspection.defaults[key].source,
        "work_order"
    );
    let pair = ModelPreference {
        model: "saved".into(),
        effort: None,
    };
    let mut policy = Participation {
        shape: Shape::All,
        change: None,
    };
    assert_eq!(
        policy.resolve(100, Some(&pair)),
        (Shape::All, Reason::Declared)
    );
    policy.change = Some(Change::AfterInvocations {
        count: 2.try_into()?,
        shape: Shape::FacingOnly,
    });
    assert_eq!(
        policy.resolve(1, Some(&pair)),
        (Shape::All, Reason::Declared)
    );
    assert_eq!(
        policy.resolve(2, None),
        (Shape::FacingOnly, Reason::SessionUsage)
    );
    policy.change = Some(Change::SavedPreference {
        pair: pair.clone(),
        shape: shortlist(1),
    });
    assert_eq!(policy.resolve(100, None), (Shape::All, Reason::Declared));
    assert_eq!(
        policy.resolve(0, Some(&pair)),
        (shortlist(1), Reason::SavedPreference)
    );
    declaration
        .statements
        .insert(key.into(), Statement::Value(json!(policy)));
    let roundtrip: ModeDeclaration = serde_json::from_str(&serde_json::to_string(&declaration)?)?;
    assert_eq!(roundtrip.resolve(32)?.flow.participation(), Some(&policy));
    declaration
        .statements
        .insert("work.order".into(), Statement::Value(json!("direct")));
    let err = declaration.resolve(32).err().unwrap();
    assert_eq!(err.0[0].rule, "runtime.participation");
    policy.shape = Shape::FacingOnly;
    assert!(policy.validate(TurnOrder::Direct).is_err());
    policy.change = None;
    policy.validate(TurnOrder::Direct)?;
    Ok(())
}

#[test]
fn malformed_declarations_fail_on_the_flow_key() {
    let key = "flow.participation";
    let mut declaration = ModeDeclaration::empty(Mode::Ifs);
    for bad in [
        json!({"shape":{"shortlist":{"k":1,"scope":"turn","joins":"mail"}}}),
        json!({"shape":{"shortlist":{"k":0,"scope":"turn","joins":"both","returns":"addressed"}}}),
        json!({"shape":{"shortlist":{"k":3,"joins":"none","returns":"addressed"}}}),
        json!({"shape":{"shortlist":{"k":1,"scope":"turn","joins":"none","returns":{"after":0}}}}),
        json!({"shape":"all","coordinator":"peer"}),
        json!({"shape":"all","change":{"after_invocations":{"count":0,"shape":"facing_only"}}}),
        json!({"shape":"all","change":{"saved_preference":{"pair":{"model":""},"shape":"facing_only"}}}),
    ] {
        declaration
            .statements
            .insert(key.into(), Statement::Value(bad));
        let errors = declaration.resolve(32).err().unwrap();
        assert_eq!(errors.0[0].statement, key);
    }
}

#[test]
fn selection_replays_only_admissible_evidence_and_keeps_a_voice() {
    let order = ["b".into(), "a".into(), "c".into()];
    let mut ids = vec!["c".into(), "a".into(), "b".into()];
    let history = BTreeMap::from([(
        "c".into(),
        PriorActivation {
            completed_turn: 6,
            value: 0.8,
        },
    )]);
    let missed = BTreeMap::from([("b".into(), 1), ("a".into(), 2)]);
    let empty = BTreeMap::new();
    let speakers = BTreeSet::from(["a".into()]);
    let input = || Selection {
        target: None,
        focus: None,
        focused_members: &[],
        previous: None,
        authored_order: &order,
        missed: &empty,
        activation: ActivationPolicy::default(),
        history: &history,
        completed_turns: 6,
        speakers: None,
    };
    let select = |from: &[String], shape: Shape, rules| {
        let mut chosen = from.to_vec();
        shape.select(&mut chosen, rules);
        chosen
    };
    let one = shortlist(1);
    assert_eq!(one.limit(), Some(1));
    assert!(one.admits_mail() && one.admits_relationship());
    assert_eq!(select(&ids, one, input()), ["b"]);
    ids.reverse();
    assert_eq!(select(&ids, one, input()), ["b"]);
    assert_eq!(
        select(
            &ids,
            one,
            Selection {
                speakers: Some(&speakers),
                ..input()
            }
        ),
        ["a"]
    );
    assert_eq!(
        select(
            &ids,
            one,
            Selection {
                missed: &missed,
                ..input()
            }
        ),
        ["a"]
    );
    assert_eq!(
        select(
            &ids,
            one,
            Selection {
                focused_members: &order[2..],
                ..input()
            }
        ),
        ["c"]
    );
    assert_eq!(
        select(
            &ids,
            one,
            Selection {
                previous: Some("c"),
                ..input()
            }
        ),
        ["c"]
    );
    let activation = ActivationPolicy {
        history: Some(ActivationFade {
            turns: 1,
            weight: 0.5,
        }),
        ..ActivationPolicy::default()
    };
    assert_eq!(
        select(
            &ids,
            one,
            Selection {
                activation,
                ..input()
            }
        ),
        ["c"]
    );
    assert_eq!(
        select(
            &ids,
            one,
            Selection {
                activation,
                completed_turns: 7,
                ..input()
            }
        ),
        ["b"]
    );
    let held = Shape::Shortlist {
        k: 3.try_into().unwrap(),
        scope: Scope::Initial,
        returns: ReturnRule::Addressed,
        joins: Joins::None,
    };
    assert!(!held.admits_mail() && !held.admits_relationship());
    assert_eq!(
        select(
            &ids,
            held,
            Selection {
                missed: &missed,
                ..input()
            }
        ),
        ["c"]
    );
    assert_eq!(
        select(
            &ids,
            held,
            Selection {
                missed: &missed,
                focus: Some("b"),
                ..input()
            }
        ),
        ["b", "c"]
    );
    assert_eq!(select(&ids, Shape::All, input()), ids);
}

#[test]
fn a_flow_can_only_name_distinct_contributors_within_the_sharing_declaration() -> Result<()> {
    let mut source = ModeDeclaration::builtin(Mode::Freudian);
    let ids = source.resolve(16)?.roles.authored_order();
    let key = "flow.contributors".to_owned();
    source
        .statements
        .insert(key.clone(), Statement::Value(json!(&ids[..2])));
    assert!(source.resolve(16).is_err());
    source.statements.insert(
        "work.speaker_inputs".into(),
        Statement::Value(json!("all_contributions")),
    );
    let chosen = source.resolve(16)?;
    let eligible = BTreeSet::from([ids[0].clone(), ids[2].clone()]);
    assert_eq!(chosen.flow.contribution_senders(&eligible), ids[..1]);
    for bad in [json!([]), json!([ids[0], ids[0]]), json!(["outside"])] {
        source.statements.insert(key.clone(), Statement::Value(bad));
        assert_eq!(source.resolve(16).err().unwrap().0[0].statement, key);
    }
    Ok(())
}

#[test]
fn repeated_openings_leave_room_for_due_peers() {
    let order = ["a", "b", "c", "d", "e", "f", "g"].map(str::to_owned);
    let mut missed = BTreeMap::<String, u32>::new();
    let mut seen = BTreeSet::<String>::new();
    for turn in 0..6 {
        let mut candidates = order.to_vec();
        shortlist(3).select_with(
            &mut candidates,
            Selection {
                target: None,
                focus: None,
                focused_members: &[],
                previous: None,
                authored_order: &order,
                missed: &missed,
                activation: ActivationPolicy::default(),
                history: &BTreeMap::new(),
                completed_turns: turn,
                speakers: None,
            },
            &order[..3],
            &BTreeSet::new(),
        );
        if turn < 2 {
            assert_eq!(candidates, order[..3]);
        }
        assert_eq!(&candidates[..2], ["a", "b"]);
        assert_eq!(candidates.len(), 3);
        for id in &order {
            let count = missed.entry(id.clone()).or_default();
            if candidates.contains(id) {
                *count = 0;
                seen.insert(id.clone());
            } else {
                *count += 1;
            }
        }
    }
    assert_eq!(seen.len(), order.len());
}

#[test]
fn returns_preserve_focus_waiting_mail_and_the_only_eligible_speaker() {
    let order = ["a", "b", "c", "d"].map(str::to_owned);
    let missed = BTreeMap::from([("c".into(), 3), ("d".into(), 4)]);
    let select = |k, focus, waiting: BTreeSet<String>, speakers: BTreeSet<String>| {
        let mut candidates = order.to_vec();
        shortlist(k).select_with(
            &mut candidates,
            Selection {
                target: None,
                focus,
                focused_members: &[],
                previous: None,
                authored_order: &order,
                missed: &missed,
                activation: ActivationPolicy::default(),
                history: &BTreeMap::new(),
                completed_turns: 4,
                speakers: Some(&speakers),
            },
            &order[..2],
            &waiting,
        );
        candidates
    };
    let only_b = BTreeSet::from(["b".into()]);
    let waiting = BTreeSet::from(["a".into()]);
    assert_eq!(select(1, None, BTreeSet::new(), only_b.clone()), ["b"]);
    assert_eq!(
        select(2, Some("a"), BTreeSet::new(), only_b.clone()),
        ["a", "b"]
    );
    assert_eq!(select(2, None, waiting.clone(), only_b.clone()), ["a", "b"]);
    assert_eq!(select(2, None, BTreeSet::new(), only_b), ["d", "b"]);
    let either = BTreeSet::from(["b".into(), "c".into()]);
    assert_eq!(select(2, None, waiting, either), ["a", "c"]);
}
