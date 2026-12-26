use anyhow::Result;
use kuru_core::{
    Mode, Relationship, RelationshipKind,
    declaration::{ModeDeclaration, Statement},
    edges::{EdgeRule, JointBid, PublicVoice},
};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn joint_speech_is_an_independent_declared_choice() -> Result<()> {
    let mut declaration = ModeDeclaration::reference(Mode::Freudian);
    let original = declaration.resolve(16)?;
    let rule = original.peering.edges().rule(RelationshipKind::Alliance)?;
    assert_eq!(rule.public_voice, PublicVoice::Independent);
    assert!(serde_json::to_value(rule)?.get("public_voice").is_none());
    for (label, expected) in [
        ("members_only", PublicVoice::MembersOnly),
        ("joint", PublicVoice::Joint),
        ("independent", PublicVoice::Independent),
    ] {
        declaration.statements.insert(
            "peering.relationships".into(),
            Statement::Value(json!({"alliance":{"public_voice":label}})),
        );
        let record = serde_json::to_string(&declaration)?;
        let profile = serde_json::from_str::<ModeDeclaration>(&record)?.resolve(16)?;
        assert_eq!(
            profile
                .peering
                .edges()
                .rule(RelationshipKind::Alliance)?
                .public_voice,
            expected
        );
        assert_ne!(original.version([0; 32]), profile.version([0; 32]));
    }
    for (key, value) in [
        ("flow.contributions", json!(false)),
        ("work.speaker_inputs", json!("none")),
    ] {
        let mut unavailable = declaration.clone();
        unavailable.statements.insert(
            "peering.relationships".into(),
            Statement::Value(json!({"alliance":{"public_voice":"joint"}})),
        );
        unavailable
            .statements
            .insert(key.into(), Statement::Value(value));
        assert!(unavailable.resolve(16).is_err());
    }
    for rule in [
        json!({"public_voice":"inferred"}),
        json!({"public_voice":"joint","activate":[{"cue":"x"}],"activation":0.9}),
        json!({"public_voice":"joint","supervisor":"a"}),
    ] {
        declaration.statements.insert(
            "peering.relationships".into(),
            Statement::Value(json!({"alliance":rule})),
        );
        let refusal = declaration.resolve(16).err().expect("unavailable voice");
        assert!(
            refusal
                .0
                .iter()
                .any(|r| r.statement == "peering.relationships")
        );
    }
    Ok(())
}

#[test]
fn only_matches_from_every_member_for_the_same_relationship_count() -> Result<()> {
    let relation = Relationship::new(
        RelationshipKind::Alliance,
        vec!["a".into(), "b".into(), "c".into()],
    )?;
    let rule = EdgeRule {
        public_voice: PublicVoice::Joint,
        ..EdgeRule::default()
    };
    let offer = |statement: &str, level| JointBid {
        level,
        relationship: relation.id.clone(),
        statement: statement.into(),
    };
    let words = "Take a snapshot.";
    let mut bids = BTreeMap::from([
        ("b".into(), offer(words, 0.8)),
        ("a".into(), offer(words, 0.3)),
        ("outsider".into(), offer(words, 1.0)),
    ]);
    assert!(rule.agreement(&relation, &bids).is_none());
    bids.insert("c".into(), offer(words, 0.7));
    assert_eq!(rule.agreement(&relation, &bids), Some((words, 0.3)));
    for bid in [
        offer("Take a Snapshot.", 0.7),
        offer(words, 0.0),
        offer(words, f64::NAN),
        offer(words, 1.1),
        JointBid {
            relationship: "another".into(),
            ..offer(words, 0.7)
        },
    ] {
        bids.insert("c".into(), bid);
        assert!(rule.agreement(&relation, &bids).is_none());
    }
    for invalid in ["", " a", "a\nb", &"é".repeat(257)] {
        assert!(!offer(invalid, 0.7).valid());
    }
    assert!(offer(&"é".repeat(256), 1.0).valid());
    Ok(())
}
