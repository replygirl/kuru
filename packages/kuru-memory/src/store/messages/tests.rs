use super::*;
use crate as kuru_memory;
use crate::{MemoryStore, test_support};
use MessageDirection::{Newer, Older};
use anyhow::{Context, Result};

fn notes_scope() -> MessageScope {
    MessageScope {
        namespace: MessageNamespace {
            history_scope: crate::store::temporary_scope(),
            stream: MessageStream::Notes {
                mode: Mode::Ifs,
                owner: "owner".into(),
            },
        },
        session_id: None,
    }
}

fn from(id: Option<MessageId>) -> MessageStart {
    MessageStart::From { id, revision: None }
}

fn continuation(cursor: MessageCursor) -> MessageStart {
    MessageStart::Continue { cursor }
}

fn refused<T: std::fmt::Debug>(value: Result<T>, reason: MessageRefusal) {
    let error = value.unwrap_err();
    assert_eq!(
        error.downcast_ref::<MessageRefusal>(),
        Some(&reason),
        "{error:#}"
    );
}

#[tokio::test]
async fn forgotten_highest_sequence_is_not_reissued_after_restart() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let scope = crate::store::temporary_scope();
        let options =
            test_support::warmed_open_options(root.path().join("private"), scope.clone()).await?;
        let notes = format!("{scope}/ifs/identity/owner/notes");
        let source = MemoryStore::open(options.clone()).await?;
        source.append(&notes, "note", "forgotten").await?;
        let selected = notes_scope();
        let initial = source.message_page(&selected, Newer, from(None), 1).await?;
        let id = &initial.rows[0].id;
        let old = source.notes(&notes, 1).await?[0].sequence;
        assert_eq!(id.sequence, old);
        assert!(!initial.snapshot.historical);
        source.forget_note(&notes, old).await?;
        source.close().await?;

        let restored = MemoryStore::open(options).await?;
        restored.append(&notes, "note", "next").await?;
        let new = restored.notes(&notes, 1).await?[0].sequence;
        assert!(new > old, "deleted highest sequence {old} reused as {new}");
        assert_eq!(
            restored.lookup_message(&selected, id, None).await?.row,
            None
        );
        refused(
            restored
                .message_page(&selected, Newer, from(Some(id.clone())), 1)
                .await,
            MessageRefusal::MissingAnchor,
        );
        let prior = restored
            .lookup_message(&selected, id, Some(&initial.snapshot.revision))
            .await?;
        assert!(prior.snapshot.historical);
        assert_eq!(prior.row.as_ref(), Some(&initial.rows[0]));
        restored.close().await
    })
    .await
}

#[tokio::test]
async fn exact_and_bidirectional_pages_preserve_type_and_attribution() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let mut all = notes_scope();
        all.namespace.stream = MessageStream::History {
            mode: Mode::Ifs,
            owner: "owner".into(),
        };
        let location = format!("{}/ifs/identity/owner", all.namespace.history_scope);
        memory
            .append(&location, "legacy", r#"{"type":"not a block"}"#)
            .await?;
        let typed = Message {
            role: "assistant".into(),
            blocks: vec![ContentBlock::ToolUse {
                mcp: Some(Box::new(kuru_core::McpToolIdentity {
                    alias: "remote".into(),
                    original_name: "read".into(),
                })),
                id: "call".into(),
                name: "mcp_opaque_name".into(),
                arguments: serde_json::json!({"path":"path"}),
            }],
        };
        let mut expected = Vec::new();
        for n in 0..13 {
            let row = if n == 4 {
                typed.clone()
            } else {
                Message::text("user", format!("request {n}"))
            };
            let session = if n % 3 == 0 {
                "two"
            } else {
                expected.push(row.clone());
                "one"
            };
            memory
                .append_session_message(&location, session, &row)
                .await?;
        }
        let any = memory.message_page(&all, Newer, from(None), 32).await?;
        assert_eq!(any.rows.len(), 14);
        assert_eq!(any.rows[0].session_id, None);
        assert_eq!(
            any.rows[0].message,
            Message::text("legacy", r#"{"type":"not a block"}"#)
        );
        let one = MessageScope {
            session_id: Some("one".into()),
            ..all.clone()
        };
        let two = MessageScope {
            session_id: Some("two".into()),
            ..all.clone()
        };
        let mut reference = any
            .rows
            .iter()
            .filter(|row| row.session_id.as_deref() == Some("one"))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(
            reference
                .iter()
                .map(|e| e.message.clone())
                .collect::<Vec<_>>(),
            expected
        );
        assert!(expected.contains(&typed));
        for direction in [Newer, Older] {
            for index in [0, 3, reference.len() - 1] {
                let mut got = Vec::new();
                let mut start = from((index > 0).then(|| reference[index].id.clone()));
                loop {
                    let page = memory.message_page(&one, direction, start, 3).await?;
                    assert_eq!(page.snapshot, any.snapshot);
                    assert!((1..=3).contains(&page.rows.len()));
                    got.extend(page.rows);
                    assert!(got.len() <= reference.len() - index);
                    let Some(next) = page.next else {
                        break;
                    };
                    let opaque = serde_json::to_vec(&next)?;
                    start = continuation(serde_json::from_slice(&opaque)?);
                }
                assert_eq!(got, reference[index..]);
            }
            reference.reverse();
        }
        let id = &reference[0].id;
        assert_eq!(
            memory.lookup_message(&one, id, None).await?.row.as_ref(),
            reference.first()
        );
        assert!(memory.lookup_message(&two, id, None).await?.row.is_none());
        assert!(
            memory
                .lookup_message(&one, &any.rows[0].id, None)
                .await?
                .row
                .is_none()
        );
        refused(
            memory.lookup_message(&notes_scope(), id, None).await,
            MessageRefusal::Scope,
        );
        let mut alias = one.clone();
        alias.namespace.stream = MessageStream::Named { name: location };
        refused(
            memory.message_page(&alias, Older, from(None), 10).await,
            MessageRefusal::Scope,
        );
        let cursor = memory
            .message_page(&one, Newer, from(None), 2)
            .await?
            .next
            .unwrap();
        for scope in [&two, &all, &notes_scope()] {
            refused(
                memory
                    .message_page(scope, Newer, continuation(cursor.clone()), 2)
                    .await,
                MessageRefusal::Cursor,
            );
        }
        refused(
            memory
                .message_page(&one, Older, continuation(cursor.clone()), 2)
                .await,
            MessageRefusal::Cursor,
        );
        let mut corrupt = cursor.clone();
        corrupt.instance = "forged".into();
        refused(
            memory
                .message_page(&one, Newer, continuation(corrupt), 2)
                .await,
            MessageRefusal::Cursor,
        );
        let mut corrupt = cursor.clone();
        corrupt.after = reference.last().unwrap().id.sequence;
        refused(
            memory
                .message_page(&one, Newer, continuation(corrupt), 2)
                .await,
            MessageRefusal::Cursor,
        );
        let mut corrupt = cursor.clone();
        corrupt.after = any.rows[0].id.sequence;
        refused(
            memory
                .message_page(&one, Newer, continuation(corrupt), 2)
                .await,
            MessageRefusal::MissingAnchor,
        );
        for invalid in ["HEAD^", &"v".repeat(32)] {
            let mut corrupt = cursor.clone();
            corrupt.revision = invalid.into();
            refused(
                memory
                    .message_page(&one, Newer, continuation(corrupt), 2)
                    .await,
                MessageRefusal::Revision,
            );
        }
        for limit in [0, MAX_SESSION_SOURCE_ROWS + 1] {
            refused(
                memory.message_page(&one, Newer, from(None), limit).await,
                MessageRefusal::Limit,
            );
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn advancing_live_and_promoted_earlier_rows_never_change_the_captured_page() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let scope = notes_scope();
        let notes = format!("{}/ifs/identity/owner/notes", scope.namespace.history_scope);
        memory.append(&notes, "note", "first").await?;
        let candidate = memory.begin_candidate("candidate proposal").await?;
        let staged = candidate.view();
        staged.append(&notes, "dream", "pending").await?;
        let proposed = staged.message_page(&scope, Older, from(None), 1).await?;
        let proposed_id = &proposed.rows[0].id;
        assert_eq!(proposed.snapshot.view, candidate.branch());
        assert!(
            memory
                .lookup_message(&scope, proposed_id, None)
                .await?
                .row
                .is_none()
        );
        refused(
            memory
                .lookup_message(&scope, proposed_id, Some(&proposed.snapshot.revision))
                .await,
            MessageRefusal::Revision,
        );
        for value in ["second", "remove", "third", "fourth"] {
            memory.append(&notes, "note", value).await?;
        }
        let original = memory.message_page(&scope, Newer, from(None), 10).await?;
        assert!(original.rows[1].id.sequence > proposed_id.sequence);
        let first = memory.message_page(&scope, Newer, from(None), 2).await?;
        assert_eq!(first.rows, original.rows[..2]);
        let next = first.next.unwrap();
        refused(
            staged
                .message_page(&scope, Newer, continuation(next.clone()), 2)
                .await,
            MessageRefusal::Cursor,
        );
        let mut forged = next.clone();
        forged.revision = proposed.snapshot.revision.clone();
        refused(
            memory
                .message_page(&scope, Newer, continuation(forged), 2)
                .await,
            MessageRefusal::Revision,
        );

        memory.append(&notes, "note", "last").await?;
        let forgotten = &original.rows[2].id;
        memory.forget_note(&notes, forgotten.sequence).await?;
        let merged = candidate
            .reconcile_with_live(&staged.revision().await?, &memory.revision().await?)
            .await?;
        merged
            .candidate
            .context("candidate failed to merge")?
            .promote()
            .await?;
        let second = memory
            .message_page(&scope, Newer, continuation(next), 2)
            .await?;
        assert_eq!(second.rows, original.rows[2..4]);
        assert_eq!(second.snapshot.revision, original.snapshot.revision);
        assert!(second.snapshot.historical);
        let last = memory
            .message_page(&scope, Newer, continuation(second.next.unwrap()), 2)
            .await?;
        assert_eq!(last.rows, original.rows[4..]);
        assert!(last.next.is_none());
        assert_eq!(last.snapshot, second.snapshot);
        let live = memory.message_page(&scope, Newer, from(None), 10).await?;
        assert!(!live.snapshot.historical);
        assert_eq!(
            live.rows
                .iter()
                .map(|row| row.message.plain_text().unwrap())
                .collect::<Vec<_>>(),
            ["first", "pending", "second", "third", "fourth", "last"]
        );
        assert_eq!(&live.rows[1].id, proposed_id);
        assert!(
            memory
                .lookup_message(&scope, forgotten, None)
                .await?
                .row
                .is_none()
        );
        let at = MessageStart::From {
            id: Some(forgotten.clone()),
            revision: Some(original.snapshot.revision.clone()),
        };
        let earlier = memory.message_page(&scope, Older, at, 3).await?;
        assert_eq!(earlier.rows[0].message.plain_text(), Some("remove"));
        assert!(earlier.snapshot.historical && earlier.next.is_none());

        let other = memory.begin_candidate("abandoned proposal").await?;
        other.view().append(&notes, "dream", "abandoned").await?;
        let abandoned = other.view().revision().await?;
        other.abandon().await?;
        refused(
            memory
                .lookup_message(&scope, forgotten, Some(&abandoned))
                .await,
            MessageRefusal::Revision,
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn serialized_reply_budget_preserves_complete_rows_and_refuses_an_oversized_first()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let namespace = "legacy";
        let scope = MessageScope {
            namespace: MessageNamespace {
                history_scope: crate::store::temporary_scope(),
                stream: MessageStream::Named {
                    name: namespace.into(),
                },
            },
            session_id: None,
        };
        // JSON escapes each control character into six bytes. Two entire
        // rows cannot fit, despite their much smaller native byte count.
        let escaped = "\u{1}".repeat(MAX_SESSION_SOURCE_BYTES / 12);
        memory.append(namespace, "first", &escaped).await?;
        memory.append(namespace, "second", &escaped).await?;
        let first = memory
            .message_page(&scope, Newer, from(None), MAX_SESSION_SOURCE_ROWS)
            .await?;
        assert_eq!(first.rows.len(), 1);
        assert!(encoded_bytes(&first)? <= MAX_SESSION_SOURCE_BYTES);
        assert_eq!(first.rows[0].message.plain_text(), Some(escaped.as_str()));
        let next = memory
            .message_page(&scope, Newer, continuation(first.next.unwrap()), 2)
            .await?;
        assert!(next.next.is_none());
        assert_eq!(next.rows[0].message.role, "second");
        memory
            .append(namespace, "oversized", &escaped.repeat(2))
            .await?;
        refused(
            memory.message_page(&scope, Older, from(None), 1).await,
            MessageRefusal::RowTooLarge,
        );
        Ok(())
    })
    .await
}
