use super::*;
use crate::{
    RelationshipActivity, RelationshipContent as Entry, RelationshipProposer, RelationshipStream,
    topology_state::MembershipRecord,
};
use kuru_core::Relationship;

#[tokio::test]
async fn peer_formation_and_later_user_activation_keep_distinct_origins_after_reopen() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            crate::project_scope(project.path())?,
        )
        .await?;
        let ids = pair(&ModeProfile::builtin(Mode::Ifs));
        let provider = Fake::new({
            let ids = ids.clone();
            move |r| {
                if deliberate(r)
                    && r.actor.ends_with(&ids[0])
                    && !r.messages.iter().any(|m| m.role == "tool")
                {
                    return answer("PRIVATE formation").with_calls(vec![call(
                        "relate",
                        json!({"kind":"alliance","members":ids}),
                    )]);
                }
                answer("ready")
            }
        });
        let mut h = Harness::new(
            config(),
            project.path(),
            MemoryStore::open(options.clone()).await?,
            provider.clone(),
            None,
        )
        .await?;
        let first = h.session.id.clone();
        let token = CancellationToken::new();
        let output = h
            .run_controlled("Both", None, "first-offer", &token)
            .await?;
        // Formation alone does not appoint the newly created alliance.
        assert!(output.relationship.is_none());
        let id = h.topology.relationships[0].id.clone();
        let second = h.new_session().await?;
        assert_ne!(first, second);
        let mut other_order = ids.to_vec();
        other_order.reverse();
        assert_eq!(
            h.relate(RelationshipKind::Alliance, other_order).await?.id,
            id
        );
        h.focus(None).await?;
        h.focus(Some(&ids[0])).await?;
        close_edge_fixture(h).await?;

        let mut h = Harness::new(
            config(),
            project.path(),
            MemoryStore::open(options).await?,
            provider,
            Some(&second),
        )
        .await?;
        let page = h.relationship_activity(&id).await?;
        assert_eq!(
            page.rows,
            [
                RelationshipActivity {
                    formed: false,
                    session: second,
                    turn: None,
                    proposer: RelationshipProposer::User
                },
                RelationshipActivity {
                    formed: true,
                    session: first,
                    turn: Some("first-offer".into()),
                    proposer: RelationshipProposer::Peer(ids[0].clone())
                },
            ]
        );
        assert!(!page.formation_missing && page.next.is_none());
        h.focus(Some(&id)).await?;
        let rows = h.relationship_activity(&id).await?.rows;
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .filter(|row| !row.formed)
                .all(|row| row.proposer == RelationshipProposer::User)
        );
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn engagement_commits_with_the_turn_even_when_the_rule_immediately_expires() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut edges = Edges::default();
        edges.0.insert(
            RelationshipKind::Protection,
            EdgeRule {
                activate: vec![Signal::Cue("check both".into())],
                focus_turns: 1,
                ..directed()
            },
        );
        let profile = resolve(edges)?;
        let ids = pair(&profile);
        let rejecting = Arc::new(AtomicBool::new(false));
        let failed = rejecting.clone();
        let provider = Fake::new(move |_| {
            if failed.load(Ordering::SeqCst) {
                answer("PRIVATE unsettled")
            } else {
                answer("ready")
            }
        });
        let (_root, mut h) = open_edge_fixture(profile, provider).await?;
        let id = h
            .relate(RelationshipKind::Protection, ids.to_vec())
            .await?
            .id;
        h.focus(None).await?;
        let token = CancellationToken::new();
        h.run_controlled("check both", None, "activated", &token)
            .await?;
        assert!(h.session.focus.is_none());
        let page = h.relationship_activity(&id).await?;
        assert_eq!(page.rows.len(), 2);
        assert_eq!(page.rows[0].proposer, RelationshipProposer::Mode);
        assert_eq!(page.rows[0].turn.as_deref(), Some("activated"));
        rejecting.store(true, Ordering::SeqCst);
        h.reject_next_turn_settlement.store(true, Ordering::SeqCst);
        assert!(
            h.run_controlled("check both", None, "failed", &token)
                .await
                .is_err()
        );
        assert_eq!(h.relationship_activity(&id).await?.rows, page.rows);
        let history = h
            .relationship_page(&id, RelationshipStream::History, None, 32)
            .await?;
        assert!(
            history
                .rows
                .iter()
                .any(|row| row.content == Entry::PrivateReply)
        );
        assert!(!format!("{history:?}").contains("PRIVATE"));
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn activity_pages_preserve_an_unknown_formation_without_crossing_a_later_update() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let (_root, mut h) = fixture(Mode::Ifs, Fake::new(|_| answer("ready"))).await;
        let ids = pair(&h.profile);
        let relation = Relationship::new(RelationshipKind::Protection, ids.to_vec())?;
        let id = relation.id.clone();
        let mut membership = MembershipRecord::from_topology(&h.topology);
        membership.relationships.push(relation);
        let key = crate::engine::checked_state_keys(&h.scope, &h.profile)?.membership;
        h.memory
            .put(&key, &serde_json::to_value(membership)?)
            .await?;
        assert!(h.relationship_activity(&ids[0]).await.is_err());
        let old = h.relationship_activity(&id).await?;
        assert!(old.rows.is_empty() && old.formation_missing);
        // Exercise the real state-page boundary without running 256 turns.
        let updates = (0..kuru_memory::MAX_STATE_BATCH_KEYS)
            .map(|n| {
                (
                    format!(
                        "{}/ifs/relationship-review/{id}/activity/{n:039}-{}",
                        h.scope,
                        uuid::Uuid::new_v4()
                    ),
                    json!(RelationshipActivity {
                        formed: false,
                        session: h.session.id.clone(),
                        turn: Some(format!("retained-{n}")),
                        proposer: RelationshipProposer::Mode,
                    }),
                )
            })
            .collect::<Vec<_>>();
        h.memory.put_many(&updates).await?;
        h.focus(Some(&id)).await?;
        let first = h.relationship_activity(&id).await?;
        assert!(!first.formation_missing);
        assert_eq!(first.rows.len(), kuru_memory::MAX_STATE_BATCH_KEYS);
        h.focus(Some(&id)).await?;
        let last = first.next.unwrap().read().await?;
        assert!(last.formation_missing && last.next.is_none());
        assert_eq!(last.rows.len(), 1);
        assert_eq!(last.rows[0].proposer, RelationshipProposer::User);
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn pool_exposes_last_modeled_report_and_retains_archived_peers_without_instructions()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = Fake::new(|_| answer("unused"));
        let (_root, mut h) = fixture(Mode::Ifs, provider.clone()).await;
        let seed = h.topology.parts[0].clone();
        h.apply_dream(vec![DreamProposal::Add {
            name: "Observer".into(),
            role: seed.role.clone(),
            instruction: "PRIVATE tendency".into(),
        }])
        .await?;
        let id = h
            .topology
            .parts
            .iter()
            .find(|p| p.name == "Observer")
            .unwrap()
            .id
            .clone();
        let relation = h
            .relate(
                RelationshipKind::Alliance,
                vec![id.clone(), seed.id.clone()],
            )
            .await?;
        let notes = format!("{}/notes", h.namespace(&relation.id));
        h.memory
            .append(&notes, "note", "retained for the pair")
            .await?;
        let live = h.pool_review().await?;
        assert_eq!(live.mode, Mode::Ifs);
        assert_eq!(live.session, h.session.id);
        assert!(live.relationships[0].focused && live.relationships[0].live);
        assert!(
            live.parts
                .iter()
                .all(|p| p.active && p.available && p.report.is_none())
        );
        assert!(!format!("{live:?}").contains("PRIVATE"));
        let keys = crate::engine::checked_state_keys(&h.scope, &h.profile)?;
        for note in ["earlier", "last"] {
            let value = crate::topology_state::report_value(
                &id,
                &StateReport {
                    activation: 0.91,
                    note: note.into(),
                },
            )?;
            h.memory.put(&keys.state_report(&id), &value).await?;
        }
        h.apply_dream(vec![DreamProposal::Retire { id: id.clone() }])
            .await?;
        h.focus(Some(&seed.id)).await?;
        let before = h.memory.revision().await?;
        let current = h.pool_review().await?;
        let part = current.parts.iter().find(|p| p.id == id).unwrap();
        assert_eq!(part.role, seed.role);
        assert!(!part.active && !part.available && !part.focused);
        assert!(current.parts.iter().any(|p| p.id == seed.id && p.focused));
        let report = part.report.as_ref().unwrap();
        assert_eq!(report.note, "last");
        assert_eq!(report.activation, 0.91);
        let link = &current.relationships[0];
        assert!(!link.live && !link.focused);
        assert_eq!(link.relation, relation);
        let page = h
            .relationship_page(&relation.id, RelationshipStream::Notes, None, 2)
            .await?;
        assert_eq!(
            page.rows[0].content,
            Entry::Note("retained for the pair".into())
        );
        assert_eq!(before, h.memory.revision().await?);
        assert!(provider.requests.lock().unwrap().is_empty());
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn only_a_matching_public_answer_and_authorized_notes_leave_a_relationship() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let members = pair(&kuru_core::ModeProfile::builtin(Mode::Ifs));
        let alliance = kuru_core::Relationship::new(RelationshipKind::Alliance, members.to_vec())?;
        let provider = Fake::new(move |r| {
            if deliberate(r) && alliance.members.iter().any(|id| r.actor.ends_with(id)) {
                answer("PRIVATE draft").with_calls(vec![joint_offer(r, Some(&alliance)).unwrap()])
            } else {
                answer("Shared reply")
            }
        });
        let (_root, mut h) = fixture(Mode::Ifs, provider.clone()).await;
        let id = h
            .relate(RelationshipKind::Alliance, members.to_vec())
            .await?
            .id;
        let first_session = h.session.id.clone();
        assert_eq!(h.run("PRIVATE prompt").await?.speaker, id);
        let namespace = h.namespace(&id);
        let notes = format!("{namespace}/notes");
        h.memory
            .append(
                &format!("{}/notes", h.namespace(&members[0])),
                "note",
                "PRIVATE member",
            )
            .await?;
        h.memory.append(&notes, "note", "pair only").await?;
        h.memory.append(&notes, "dream", "later summary").await?;
        h.memory.append(&notes, "unknown", "PRIVATE role").await?;
        let second_session = h.new_session().await?;
        let messages = [
            Message::text("user", "PRIVATE input"),
            Message::text("assistant", "Shared reply"),
            Message::text("assistant", "PRIVATE draft"),
            Message::tool_result(
                "PRIVATE call",
                json!({"result_id":"PRIVATE receipt"}),
                false,
            ),
            Message {
                role: "assistant".into(),
                blocks: vec![
                    ContentBlock::Text {
                        text: "Shared reply".into(),
                    },
                    ContentBlock::ReasoningSummary {
                        text: "PRIVATE reasoning".into(),
                    },
                    ContentBlock::ToolUse {
                        mcp: None,
                        id: "PRIVATE call".into(),
                        name: "shell".into(),
                        arguments: json!({"secret":"PRIVATE args"}),
                    },
                ],
            },
            Message::text("PRIVATE unknown", "PRIVATE row"),
        ];
        for message in &messages {
            h.memory
                .append_session_message(&namespace, &second_session, message)
                .await?;
        }
        let history = RelationshipStream::History;
        let notes_stream = RelationshipStream::Notes;
        let calls = provider.requests.lock().unwrap().len();
        let revision = h.memory.revision().await?;
        let first = h.relationship_page(&id, history, None, 3).await?;
        assert_eq!(first.snapshot.revision, revision);
        assert_eq!(first.rows.len(), 3);
        assert_eq!(first.rows[0].content, Entry::Withheld);
        assert_eq!(first.rows[1].content, Entry::ToolRequest);
        assert_eq!(first.rows[2].content, Entry::ToolReceipt);
        let cursor = first.next.unwrap();
        assert!(
            h.relationship_page(&members[0], history, None, 2)
                .await
                .is_err()
        );
        assert!(
            h.relationship_page(&id, notes_stream, Some(cursor.clone()), 2)
                .await
                .is_err()
        );
        let notes_page = h.relationship_page(&id, notes_stream, None, 2).await?;
        assert_eq!(notes_page.rows[0].content, Entry::Withheld);
        assert_eq!(
            notes_page.rows[1].content,
            Entry::Note("later summary".into())
        );
        assert_eq!(revision, h.memory.revision().await?);
        h.memory.append(&notes, "note", "new note").await?;
        h.memory.append(&namespace, "user", "later input").await?;
        let before = h.memory.revision().await?;
        let tail = h.relationship_page(&id, history, Some(cursor), 128).await?;
        let older_notes = h
            .relationship_page(&id, notes_stream, notes_page.next, 3)
            .await?;
        assert_eq!(before, h.memory.revision().await?);
        assert_eq!(tail.snapshot.revision, revision);
        assert!(tail.snapshot.historical && older_notes.snapshot.historical);
        assert_eq!(older_notes.rows.len(), 1);
        assert_eq!(older_notes.rows[0].content, Entry::Note("pair only".into()));
        assert_eq!(tail.rows[0].content, Entry::PrivateReply);
        assert_eq!(tail.rows[1].content, Entry::PrivateReply);
        assert_eq!(tail.rows[2].content, Entry::PrivateInput);
        assert_eq!(
            tail.rows[1].session.as_deref(),
            Some(second_session.as_str())
        );
        assert!(
            tail.rows
                .iter()
                .any(|row| row.session.as_deref() == Some(first_session.as_str())
                    && row.content == Entry::MatchesPublicAnswer("Shared reply".into()))
        );
        let rows = first.rows.iter().chain(&tail.rows).collect::<Vec<_>>();
        assert_eq!(
            rows.len() as u64 + 1,
            h.memory.history_window(&namespace, 0).await?.total_rows
        );
        assert!(
            rows.windows(2)
                .all(|pair| pair[0].id.sequence > pair[1].id.sequence)
        );
        assert!(!format!("{rows:?} {older_notes:?}").contains("PRIVATE"));
        assert_eq!(calls, provider.requests.lock().unwrap().len());
        close_edge_fixture(h).await
    })
    .await
}
