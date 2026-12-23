use std::sync::Arc;

use kuru_core::{
    ActorPhase, DeclaredMemory, Mode, ModeProfile,
    visibility::{Flow, Request, SharedStore, Source, VisibilityRule, VisibilityRules},
};

fn request(actor: &str, completed_turns: usize) -> Request<'_> {
    Request {
        scope: "project/example",
        session: "one",
        view: "main",
        actor,
        phase: ActorPhase::Speak,
        completed_turns,
    }
}

fn rule(id: &str, actor: &str, source: Source) -> VisibilityRule {
    VisibilityRule {
        id: id.into(),
        actor: Some(actor.into()),
        source,
        from_turn: 1,
        until_turn: Some(3),
    }
}

fn store(reader: &str, writer: &str) -> SharedStore {
    SharedStore {
        name: "memo".into(),
        readers: [reader.to_owned()].into(),
        writers: [writer.to_owned()].into(),
    }
}

#[test]
fn checked_grants_replay_the_recorded_interval_and_preserve_one_way_sharing() {
    let mut profile = ModeProfile::builtin(Mode::Freudian);
    let ids = profile.roles.authored_order();
    let [reader, writer, other] = &ids[..3] else {
        unreachable!()
    };
    let restrictions = VisibilityRules {
        withhold: vec![
            rule("history", reader, Source::History {}),
            rule("private-note", reader, Source::Notes {}),
            rule("public", reader, Source::Transcript {}),
            rule("across", writer, Source::CrossSessionSummaries {}),
            rule(
                "read",
                reader,
                Source::Read {
                    store: "memo".into(),
                },
            ),
            rule(
                "write",
                writer,
                Source::Write {
                    store: "memo".into(),
                },
            ),
            rule("peer", reader, Source::Peer { id: writer.clone() }),
            rule(
                "inbound",
                reader,
                Source::Receive {
                    sender: writer.clone(),
                    flow: Flow::Contribution,
                },
            ),
            rule(
                "anonymous",
                other,
                Source::Attribution {
                    sender: reader.clone(),
                    flow: Flow::Mail,
                },
            ),
        ],
    };
    let memory = DeclaredMemory {
        stores: vec![store(reader, writer)],
        ..Default::default()
    };
    let restored: VisibilityRules =
        serde_json::from_slice(&serde_json::to_vec(&restrictions).unwrap()).unwrap();
    let memory_copy: DeclaredMemory =
        serde_json::from_slice(&serde_json::to_vec(&memory).unwrap()).unwrap();
    assert_eq!(restored, restrictions);
    assert_eq!(memory_copy, memory);
    profile.visibility = Arc::new(restored);
    profile.memory = Arc::new(memory_copy);
    profile.validate(32).unwrap();
    for turn in [0, 1, 2, 3, 1, 0] {
        let hidden = (1..3).contains(&turn);
        let grant = profile.grant(request(reader, turn)).unwrap();
        let producer = profile.grant(request(writer, turn)).unwrap();
        let third = profile.grant(request(other, turn)).unwrap();
        assert_eq!(grant.history(), !hidden);
        assert_eq!(grant.notes(), !hidden);
        assert_eq!(grant.transcript(), !hidden);
        assert!(producer.history());
        assert_eq!(producer.cross_session(), !hidden);
        assert_eq!(grant.readable_stores().count(), usize::from(!hidden));
        assert!(grant.shared_store("memo", true).is_err());
        assert!(producer.shared_store("memo", false).is_err());
        assert_eq!(producer.writable_stores().count(), usize::from(!hidden));
        assert!(third.shared_store("memo", false).is_err());
        assert!(third.shared_store("memo", true).is_err());
        if hidden {
            assert!(grant.shared_store("memo", false).is_err());
            assert!(producer.shared_store("memo", true).is_err());
            assert!(
                grant
                    .withheld()
                    .iter()
                    .any(|(kind, id)| *kind == "notes" && id == "private-note")
            );
        } else {
            assert_eq!(
                grant.shared_store("memo", false).unwrap(),
                producer.shared_store("memo", true).unwrap()
            );
        }
        let knowledge = profile.knowledge(reader, turn);
        assert_eq!(knowledge.knows(writer), !hidden);
        assert_eq!(knowledge.anonymous(writer, Flow::Mail).is_some(), hidden);
        assert_eq!(
            knowledge.denied(writer, Flow::Contribution),
            hidden.then_some("inbound")
        );
        assert_eq!(knowledge.denied(writer, Flow::Mail), None);
        let other_view = profile.knowledge(other, turn);
        assert!(other_view.knows(reader));
        assert_eq!(other_view.anonymous(reader, Flow::Mail).is_some(), hidden);
    }
    let expected = request(reader, 0);
    let grant = profile.grant(expected).unwrap();
    grant.check(expected, grant.namespace()).unwrap();
    assert!(grant.check(expected, "other").is_err());
    for altered in [
        request(writer, 0),
        request(reader, 1),
        Request {
            session: "two",
            ..expected
        },
        Request {
            view: "candidate",
            ..expected
        },
        Request {
            scope: "project/other",
            ..expected
        },
        Request {
            phase: ActorPhase::Compact,
            ..expected
        },
    ] {
        assert!(grant.check(altered, grant.namespace()).is_err());
    }
}

#[test]
fn unsupported_or_foreign_declarations_are_rejected_at_load_and_request() {
    let profile = ModeProfile::builtin(Mode::Freudian);
    let ids = profile.roles.authored_order();
    let (actor, peer) = (&ids[0], &ids[1]);
    let invalid = |candidate: &ModeProfile| {
        assert!(candidate.validate(32).is_err());
        assert!(candidate.grant(request(actor, 0)).is_err());
    };
    let original = rule("id", actor, Source::History {});
    for withhold in [
        vec![original.clone(), original.clone()],
        vec![rule("bad id", actor, Source::History {})],
        vec![rule("id", "invalid", Source::History {})],
        vec![rule(
            "id",
            actor,
            Source::Peer {
                id: "unknown".into(),
            },
        )],
        vec![rule(
            "id",
            actor,
            Source::Read {
                store: "undeclared".into(),
            },
        )],
        vec![VisibilityRule {
            until_turn: Some(1),
            ..original.clone()
        }],
    ] {
        invalid(&ModeProfile {
            visibility: Arc::new(VisibilityRules { withhold }),
            ..profile.clone()
        });
    }
    for stores in [
        vec![store(actor, peer), store(peer, actor)],
        vec![store("stranger", peer)],
        vec![store(actor, "stranger")],
        vec![SharedStore {
            name: "../identity".into(),
            ..store(actor, peer)
        }],
    ] {
        invalid(&ModeProfile {
            memory: Arc::new(DeclaredMemory {
                stores,
                ..Default::default()
            }),
            ..profile.clone()
        });
    }
    for kind in ["history", "notes", "other"] {
        assert!(
            serde_json::from_value::<Source>(serde_json::json!({"kind":kind,"owner":peer}))
                .is_err()
        );
    }
}
