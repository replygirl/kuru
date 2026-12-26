#![cfg(test)]

use kuru_core::{
    Contribution, Mode, Relationship,
    RelationshipKind::{Alliance, Protection},
    declaration::{ModeDeclaration, Statement},
    edges::{Address, Direction, EdgeRule, Edges, Sides, Signal},
    validate_contributions,
};
use std::collections::BTreeMap;

fn declared(rule: EdgeRule) -> ModeDeclaration {
    let mut declaration = ModeDeclaration::empty(Mode::Ifs);
    let edges = Edges(BTreeMap::from([(Protection, rule)]));
    declaration.statements.insert(
        "peering.relationships".into(),
        Statement::Value(serde_json::to_value(edges).unwrap()),
    );
    declaration
}

#[test]
fn blank_and_oversized_relationship_templates_are_refused_before_activation() {
    for instruction in [" ".to_owned(), "one\ntwo".into(), "é".repeat(1025)] {
        let errors = declared(EdgeRule {
            instruction,
            ..EdgeRule::default()
        })
        .resolve(16)
        .err()
        .unwrap();
        assert!(
            errors
                .0
                .iter()
                .any(|r| r.statement == "peering.relationships"
                    && r.rule == "runtime.valid_edges"
                    && r.reason.contains("instruction"))
        );
    }
    let mut declaration = declared(EdgeRule {
        instruction: "é".repeat(1024),
        ..EdgeRule::default()
    });
    let resolved = declaration.resolve(16).unwrap();
    let edges = resolved.peering.edges();
    assert!(edges.rule(Alliance).is_err());
    assert_eq!(edges.rule(Protection).unwrap().instruction.len(), 2048);
    declaration
        .statements
        .insert("peering.relationships".into(), Statement::None);
    assert!(
        declaration
            .resolve(16)
            .unwrap()
            .peering
            .edges()
            .0
            .is_empty()
    );
}

#[test]
fn invalid_members_sides_and_lifecycle_never_form_an_edge() {
    let sides = |first: &str, others: &str| {
        Some(Sides {
            first: first.into(),
            others: others.into(),
        })
    };
    for rule in [
        EdgeRule {
            min_members: 1,
            ..Default::default()
        },
        EdgeRule {
            min_members: 4,
            max_members: 3,
            ..Default::default()
        },
        EdgeRule {
            max_members: 5,
            ..Default::default()
        },
        EdgeRule {
            focus_turns: 0,
            ..Default::default()
        },
        EdgeRule {
            direction: Direction::FirstToOthers,
            ..Default::default()
        },
        EdgeRule {
            sides: sides("same", "same"),
            ..Default::default()
        },
        EdgeRule {
            sides: sides("", "right"),
            ..Default::default()
        },
        EdgeRule {
            activate: vec![Signal::Cue(" ".into())],
            ..Default::default()
        },
        EdgeRule {
            end: vec![Signal::Cue("stop".into()); 33],
            ..Default::default()
        },
        EdgeRule {
            activate: vec![Signal::Report {
                at_least: 1.1,
                side: None,
            }],
            ..Default::default()
        },
        EdgeRule {
            sides: sides("left", "right"),
            end: vec![Signal::Report {
                at_least: 0.1,
                side: Some("other".into()),
            }],
            ..Default::default()
        },
        EdgeRule {
            activation: Some(0.4),
            ..Default::default()
        },
        EdgeRule {
            activation: Some(-0.1),
            activate: vec![Signal::Cue("join".into())],
            ..Default::default()
        },
    ] {
        assert!(declared(rule.clone()).resolve(16).is_err(), "{rule:?}");
    }
}

#[test]
fn an_address_rule_covers_members_other_parts_and_the_relationship_itself() {
    let edge = Relationship::new(Protection, vec!["a".into(), "b".into()]).unwrap();
    let mut rule = EdgeRule::default();
    let routes = [
        ("a", "b"),
        ("a", "c"),
        ("c", "b"),
        ("c", "d"),
        ("c", edge.id.as_str()),
    ];
    for &(from, to) in &routes {
        assert!(rule.allows(&edge, "a", from, to));
    }
    rule.address = Address {
        members: false,
        to_outside: false,
        from_outside: false,
        outside: false,
        relationship: false,
    };
    for &(from, to) in &routes {
        assert!(!rule.allows(&edge, "a", from, to));
    }
    assert!(!rule.allows(&edge, "a", &edge.id, "b"));
}

#[test]
fn a_nonmember_or_forged_draft_is_rejected_before_relationship_dispatch() {
    let edge = Relationship::new(Protection, vec!["a".into(), "b".into()]).unwrap();
    let drafts = BTreeMap::from([
        ("a".into(), "actual".into()),
        ("c".into(), "outsider".into()),
    ]);
    let draft = |id: &str, body: &str| Contribution {
        sender: id.into(),
        text: body.into(),
    };
    let check =
        |items: &[Contribution]| validate_contributions(&edge.id, Some(&edge), &drafts, items);
    assert!(check(&[draft("a", "actual")]).is_ok());
    assert!(check(&[draft("c", "outsider")]).is_err());
    assert!(check(&[draft("a", "changed")]).is_err());
    assert!(check(&[draft("b", "invented")]).is_err());
    assert!(check(&[draft("a", "actual"), draft("a", "actual")]).is_err());
    assert!(EdgeRule::default().identity(&edge, "c", &[]).is_err());
}
