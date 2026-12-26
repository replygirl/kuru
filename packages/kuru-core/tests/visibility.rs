#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use std::sync::Arc;

use kuru_core::{
    ActorPhase, DeclaredMemory, MemoryLayout, Mode, ModeProfile, NoteRevision,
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
fn note_authority_follows_the_typed_layout_part_phase_and_visibility() {
    let mut profile = ModeProfile::builtin(Mode::Ifs);
    let ids = profile.roles.authored_order();
    let actor = &ids[0];
    let peer = &ids[1];
    let reference = profile.grant(request(actor, 4)).unwrap();
    assert!(!reference.can_revise_notes());
    assert!(!profile.memory.notify_on_correction());
    assert_eq!(
        reference.notes_namespace(),
        format!("{}/notes", reference.namespace())
    );
    let policy = DeclaredMemory {
        layout: MemoryLayout::Grouped {
            history: "journal".into(),
            notes: "observations".into(),
        },
        note_revision: Some(NoteRevision {
            parts: [actor.clone()].into(),
            after_turns: 1,
        }),
        notify_on_correction: true,
        stores: vec![store(actor, peer)],
        consolidation: Some(profile.memory.consolidation_plan(&ids)),
        ..Default::default()
    };
    let copy: DeclaredMemory =
        serde_json::from_value(serde_json::to_value(&policy).unwrap()).unwrap();
    assert_eq!(copy, policy);
    profile.memory = Arc::new(copy);
    profile.validate(100).unwrap();
    assert!(profile.memory.notify_on_correction());
    assert!(!profile.grant(request(actor, 0)).unwrap().can_revise_notes());
    assert!(!profile.grant(request(peer, 1)).unwrap().can_revise_notes());
    let grant = profile.grant(request(actor, 1)).unwrap();
    assert!(grant.can_revise_notes());
    assert_eq!(
        grant.namespace(),
        format!("project/example/ifs/private/{actor}/journal")
    );
    assert_eq!(
        grant.notes_namespace(),
        format!("project/example/ifs/private/{actor}/observations")
    );
    assert_eq!(
        grant.shared_store("memo", false).unwrap(),
        "project/example/ifs/stores/memo"
    );
    assert!(
        !profile
            .grant(Request {
                view: "candidate",
                ..request(actor, 1)
            })
            .unwrap()
            .can_revise_notes()
    );
    assert!(
        !profile
            .grant(Request {
                phase: ActorPhase::Dream,
                ..request(actor, 1)
            })
            .unwrap()
            .can_revise_notes()
    );
    profile.visibility = Arc::new(VisibilityRules {
        withhold: vec![rule("private", actor, Source::Notes {})],
    });
    assert!(!profile.grant(request(actor, 1)).unwrap().can_revise_notes());
    assert!(profile.grant(request(actor, 3)).unwrap().can_revise_notes());
    let mut invalid = policy;
    invalid
        .note_revision
        .as_mut()
        .unwrap()
        .parts
        .insert("foreign".into());
    profile.memory = Arc::new(invalid);
    assert!(profile.validate(100).is_err());
    assert!(profile.grant(request(actor, 3)).is_err());
}

#[test]
fn private_layout_refuses_escaped_colliding_and_foreign_keys() {
    for layout in [
        MemoryLayout::Grouped {
            history: "h".into(),
            notes: "h".into(),
        },
        MemoryLayout::Grouped {
            history: "h".into(),
            notes: "../other".into(),
        },
        MemoryLayout::Suffix {
            name: "notes".into(),
        },
        MemoryLayout::Suffix {
            name: "too-long".repeat(10),
        },
    ] {
        assert!(layout.resolve("project/sample", Mode::Ifs, "part").is_err());
    }
    for actor in [".", "other/part", "\0", ""] {
        assert!(
            MemoryLayout::default()
                .resolve("project/sample", Mode::Ifs, actor)
                .is_err()
        );
    }
    for value in [
        serde_json::json!({"kind": "reference", "owner":"other"}),
        serde_json::json!({"kind": "grouped", "history":"h", "notes":"n", "owner":"other"}),
        serde_json::json!({"kind": "path", "location": "other"}),
    ] {
        assert!(serde_json::from_value::<MemoryLayout>(value).is_err());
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
            rule("past-state", reader, Source::Timeline {}),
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
        timeline: vec![reader.clone(), writer.clone()],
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
        assert_eq!(grant.timeline(), !hidden);
        assert_eq!(producer.timeline(), !hidden);
        assert!(!third.timeline());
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

#[test]
fn profile_rights_follow_the_active_principal_and_the_declared_audience() -> anyhow::Result<()> {
    use kuru_core::{
        ProfileAccess, ProfileRead,
        declaration::{ModeDeclaration, Statement},
    };
    use serde_json::json;
    let mut mode = ModeDeclaration::reference(Mode::Ifs);
    let mut parts = mode.resolve(16)?.roles.seeds();
    let (writer, reader, other) = (&parts[0].id, &parts[1].id, &parts[2].id);
    let key = "memory.profile";
    assert!(mode.resolve(16)?.memory.profile().is_none());
    mode.statements.insert(key.into(), Statement::None);
    assert!(mode.resolve(16)?.memory.profile().is_none());
    for invalid in [
        json!({"readers":[],"writers":[]}),
        json!({"readers":"active","writers":"active"}),
        json!({"readers":["unknown"],"writers":[]}),
        json!({"readers":[],"writers":["unknown"]}),
        json!({"readers":[],"writers":[writer],"proposals":true}),
        json!({"readers":"active","writers":[],"unreviewed":true}),
    ] {
        mode.statements
            .insert(key.into(), Statement::Value(invalid));
        assert!(
            mode.resolve(16)
                .is_err_and(|errors| errors.0.iter().any(|e| e.statement == key))
        );
    }
    mode.statements.insert(
        key.into(),
        Statement::Value(json!({"readers":[reader],"writers":[writer]})),
    );
    let profile = mode.resolve(16)?;
    assert_eq!(
        profile.grant(request(reader, 0))?.profile(),
        ProfileAccess {
            read: Some(ProfileRead::Current),
            ..Default::default()
        }
    );
    assert_eq!(
        profile.grant(request(writer, 0))?.profile(),
        ProfileAccess {
            write: true,
            ..Default::default()
        }
    );
    assert!(!profile.grant(request(other, 0))?.uses_personal());
    for phase in [ActorPhase::Compact, ActorPhase::Dream] {
        assert!(
            !profile
                .grant(Request {
                    phase,
                    ..request(reader, 0)
                })?
                .uses_personal()
        );
    }
    assert!(
        !profile
            .grant(Request {
                view: "candidate",
                ..request(reader, 0)
            })?
            .uses_personal()
    );
    mode.statements.insert(
        key.into(),
        Statement::Value(
            json!({"readers":"active","writers":[],"proposals":true,"confirmed_only":true}),
        ),
    );
    let mut profile = mode.resolve(16)?;
    profile.visibility = Arc::new(VisibilityRules {
        withhold: vec![
            rule("hide", reader, Source::ReadProfile {}),
            rule("hold", writer, Source::WriteProfile {}),
        ],
    });
    assert!(!profile.grant(request(reader, 1))?.uses_personal());
    let held = profile.grant(request(writer, 1))?;
    assert!(held.uses_personal() && !held.profile().suggest);
    assert_eq!(held.profile().read, Some(ProfileRead::Confirmed));
    let allowed = profile.grant(request(reader, 3))?.profile();
    assert!(allowed.suggest && !allowed.write);
    let mut newcomer = parts[0].clone();
    newcomer.id = "newcomer".into();
    newcomer.name = "A newly admitted part".into();
    parts.push(newcomer);
    let checked = |id, parts: &[kuru_core::Part]| -> anyhow::Result<bool> {
        Ok(profile
            .grant_current(request(id, 3), &Default::default(), None, Some(parts))?
            .uses_personal())
    };
    assert!(!profile.grant(request("newcomer", 3))?.uses_personal());
    assert!(checked("newcomer", &parts)?);
    profile.check_personal_identity("newcomer", &parts, &[])?;
    parts.last_mut().unwrap().active = false;
    assert!(!checked("newcomer", &parts)?);
    parts[0].instruction.push_str("Replaced.");
    assert!(!checked(&parts[0].id, &parts)?);
    assert!(
        profile
            .check_personal_identity(&parts[0].id, &parts, &[])
            .is_err()
    );
    Ok(())
}
