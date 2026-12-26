#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use anyhow::Result;
use kuru_core::{
    Mode, Part, Relationship, RelationshipKind, RelationshipOrigin, canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
    edges::Direction,
    interaction::{Conflict, Ending, Refusal, Step},
};
use serde_json::json;
use uuid::Uuid;

fn mode() -> Result<ModeDeclaration> {
    let mut mode = ModeDeclaration::empty(Mode::default());
    let instruction = canonical_peer_instruction("Give a fixture answer")?;
    let peers = ["a", "b", "c", "d", "e", "f"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: "peer".into(),
        instruction: instruction.clone(),
        active: true,
    });
    for (key, value) in [
        ("roles.seeds", json!(peers)),
        (
            "peering.relationships",
            json!({
                "chorus":{
                    "instruction":"Carry the opening question to the responders.",
                    "min_members":3,"max_members":5,"direction":"first_to_others",
                    "sides":{"first":"opener","others":"responders"},
                    "blends":[{"name":"counterpoint","members":{
                        "a":{"degree":0.75,"expression":"Listen closely to b"},
                        "b":{"degree":0.2,"expression":"Respond quietly"},
                        "c":{"degree":0.05,"expression":"Join at the close"}}}],
                    "conflict":{"matter":"pace","scope":"shared",
                        "endings":["agreement","confrontation","limit","third_position"]}
                },
                "protection":{}
            }),
        ),
        (
            "peering.consent",
            json!({"contact":"decline","join":"hold"}),
        ),
        ("work.apparent_origin", json!({"a":"b"})),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    Ok(mode)
}

#[test]
fn named_membership_round_trips_beside_stable_reference_kinds() -> Result<()> {
    let mode = mode()?;
    let saved: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    assert_eq!(saved, mode);
    let profile = saved.resolve(16)?;
    let edges = profile.peering.edges();
    let kind = edges.kind("CHORUS")?;
    assert_eq!(kind.to_string(), "chorus");
    assert!(edges.kind("polarization").is_err());
    let rule = edges.rule(kind)?;
    assert_eq!(rule.direction, Direction::FirstToOthers);
    assert_eq!(profile.interactions.consent[&Step::Join], Refusal::Hold);
    assert_eq!(profile.interactions.apparent_origin["a"], "b");
    let peers = profile.roles.seeds();
    let active = peers.iter().map(|p| p.id.clone()).collect();
    let relation = |n| {
        profile.peering.relationship(
            &RelationshipOrigin::User,
            kind,
            peers.iter().take(n).map(|p| p.id.clone()).collect(),
            &active,
        )
    };
    assert!(relation(2).is_err());
    assert!(relation(6).is_err());
    let trio = relation(3)?;
    assert!(rule.allows(&trio, "a", "a", "b"));
    assert!(!rule.allows(&trio, "a", "c", "a"));
    let group = relation(5)?;
    assert!(rule.blend(&group).is_none());
    assert!(rule.blend(&trio).is_some());
    let message = rule.identity(&trio, "a", &peers[..3].iter().collect::<Vec<_>>())?;
    assert!(
        message.contains("counterpoint")
            && message.contains("first_to_others")
            && message.contains("Listen closely to b")
    );
    assert!(!message.contains("polarization"));
    assert!(
        !rule
            .identity(&trio, "a", &[&peers[0]])?
            .contains("counterpoint")
    );
    assert!(
        !peers[0]
            .offered_instruction(edges.reference_kinds())
            .contains("polarization")
    );
    assert_eq!(peers[0].offered_instruction(true), peers[0].instruction);
    assert_eq!(serde_json::from_value::<Relationship>(json!(group))?, group);
    for kind in [
        RelationshipKind::Protection,
        RelationshipKind::Alliance,
        RelationshipKind::Polarization,
    ] {
        let stored = Relationship::new(kind, trio.members.clone())?;
        assert_ne!(stored.id, trio.id);
        assert_eq!(
            stored.id,
            Uuid::new_v5(
                &Uuid::NAMESPACE_URL,
                format!("kuru:relationship:v1:{kind}:1:a1:b1:c").as_bytes()
            )
            .to_string()
        );
    }
    Ok(())
}

#[test]
fn single_exchange_is_opt_in_and_an_ordinary_conflict_keeps_its_encoding() -> Result<()> {
    let key = "peering.relationships";
    let reference = mode()?;
    let configured = |field: &str, value| {
        let mut selected = reference.clone();
        let Statement::Value(edges) = selected.statements.get_mut(key).unwrap() else {
            unreachable!()
        };
        edges["chorus"]["conflict"][field] = value;
        selected
    };
    let original = reference.resolve(16)?;
    let kind = original.peering.edges().kind("chorus")?;
    let unchanged = &original.peering.edges().rule(kind)?.conflict;
    assert!(json!(unchanged).get("single_exchange").is_none());
    for enabled in [true, false] {
        let mode = configured("single_exchange", json!(enabled));
        let profile = serde_json::from_value::<ModeDeclaration>(json!(mode))?.resolve(16)?;
        assert_eq!(profile.inspection.declaration, mode);
        let rule = profile
            .peering
            .edges()
            .rule(kind)?
            .conflict
            .as_ref()
            .unwrap();
        assert_eq!(rule.single_exchange, enabled);
        if enabled {
            assert_eq!(json!(rule)["single_exchange"], true);
            assert_ne!(profile.version([0; 32]), original.version([0; 32]));
        } else {
            assert_eq!(json!(rule), json!(unchanged));
        }
    }
    for (name, value) in [
        ("single_exchange", json!("true")),
        ("single_exchange", json!(1)),
        ("single_exchange", json!(null)),
        ("single_exchange_per_member", json!(true)),
    ] {
        let errors = configured(name, value)
            .resolve(16)
            .err()
            .expect("bad exchange option");
        assert!(errors.0.iter().any(|issue| issue.statement == key));
    }
    Ok(())
}

#[test]
fn only_witnessed_endings_settle_the_open_matter() -> Result<()> {
    let profile = mode()?.resolve(16)?;
    let edges = profile.peering.edges();
    let kind = edges.kind("chorus")?;
    let relation = Relationship::new(kind, ["a", "b", "c"].map(String::from).to_vec())?;
    let rule = edges.rule(kind)?.conflict.as_ref().unwrap();
    let mut conflict = Conflict::open(rule, &relation, "a")?;
    assert!(conflict.act(rule, "a", Ending::ThirdPosition).is_err());
    assert!(conflict.act(rule, "d", Ending::Limit).is_err());
    conflict.act(rule, "b", Ending::Confrontation)?;
    conflict.act(rule, "c", Ending::Confrontation)?;
    assert_eq!(conflict.ending(), None);
    conflict.validate(rule, &relation)?;
    assert!(conflict.act(rule, "b", Ending::Confrontation).is_err());
    let mut forged = json!(conflict);
    forged["ended"] = json!("confrontation");
    assert!(
        serde_json::from_value::<Conflict>(forged)?
            .validate(rule, &relation)
            .is_err()
    );
    conflict.act(rule, "a", Ending::Confrontation)?;
    conflict.validate(rule, &relation)?;
    assert_eq!(conflict.ending(), Some(Ending::Confrontation));
    assert!(conflict.act(rule, "a", Ending::Limit).is_err());
    Ok(())
}

#[test]
fn names_partners_and_equality_are_checked_by_statement_and_rule() -> Result<()> {
    let bad = |mode: &ModeDeclaration, key: &str, rule: &str| {
        let errors = mode.resolve(16).err().expect("unsafe statement accepted");
        assert!(
            errors
                .0
                .iter()
                .any(|r| r.statement == key && r.rule == rule),
            "{errors}"
        );
    };
    let relationships = "peering.relationships";
    for (path, value) in [
        ("/instruction", json!(" ")),
        ("/max_members", json!(129)),
        ("/sides/first", json!("responders")),
        ("/blends/0/members/a/degree", json!(1.1)),
        ("/blends/0/members/c/expression", json!("")),
        ("/conflict/matter", json!("\n")),
    ] {
        let mut mode = mode()?;
        let Statement::Value(value_map) = mode.statements.get_mut(relationships).unwrap() else {
            unreachable!()
        };
        *value_map["chorus"].pointer_mut(path).unwrap() = value;
        bad(&mode, relationships, "runtime.valid_edges");
    }
    for name in [
        "",
        "CHORUS",
        "user",
        "s-y_s-t-e-m",
        "kuru",
        "unsafe/name",
        "z\0",
        "_",
        &"a".repeat(33),
    ] {
        assert!(serde_json::from_value::<RelationshipKind>(json!(name)).is_err());
    }
    for (key, value, rule) in [
        (
            relationships,
            json!({"chorus":{"commands":"everyone"}}),
            "runtime.equal_peers",
        ),
        (
            relationships,
            json!({"chorus":{"instruction":"A trio", "blends":[{"name":"unknown","members":{
            "a":{"degree":1,"expression":"open"},"missing":{"degree":0.5,"expression":"listen"}}}]}}),
            "runtime.valid_edges",
        ),
        (
            "flow.contributions",
            json!({"sender":"wrong"}),
            "runtime.truthful_record",
        ),
        (
            "flow.contributions",
            json!({"replace_text":"false"}),
            "runtime.truthful_record",
        ),
        (
            "work.apparent_origin",
            json!({"a":{"sender":"b","text":"altered"}}),
            "runtime.truthful_record",
        ),
        (
            "work.apparent_origin",
            json!({"a":"missing"}),
            "runtime.truthful_record",
        ),
        (
            "peering.consent",
            json!({"join":"override"}),
            "runtime.equal_peers",
        ),
    ] {
        let mut mode = mode()?;
        mode.statements.insert(key.into(), Statement::Value(value));
        bad(&mode, key, rule);
    }
    Ok(())
}
