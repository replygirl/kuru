use super::managed_coverage_contract_tests::checked_owner_case;
use super::*;
use crate::{MessageNamespace, MessageRefusal, MessageStream};
use kuru_core::Mode;

#[tokio::test]
async fn managed_candidate_record_reads_the_exact_staged_parent_through_private_merges()
-> Result<()> {
    checked_owner_case("candidate completion", async |writer, reader, _, _| {
        candidate_record_case(writer, reader).await
    })
    .await
}

#[tokio::test]
async fn local_candidate_record_reads_the_exact_staged_parent_through_private_merges() -> Result<()>
{
    crate::test_support::closing(async {
        let writer = MemoryStore::temporary().await?;
        candidate_record_case(&writer, &writer).await
    })
    .await
}

async fn candidate_record_case(writer: &MemoryStore, reader: &MemoryStore) -> Result<()> {
    let project = writer.status().await?.project;
    let scope = writer.history_scope(&project)?;
    let name = format!("{scope}/ifs/dream-log");
    let namespace = MessageNamespace {
        history_scope: scope.into(),
        stream: MessageStream::Named { name: name.clone() },
    };
    writer.append(&name, "dream", "inherited").await?;
    let (mut candidate, creation) = writer.begin_identified_candidate("review").await?;
    let branch = candidate.branch().to_owned();
    ensure!(reader.candidate_identity_matches(&branch, creation));
    ensure!(!reader.candidate_identity_matches(&branch, Uuid::new_v4()));
    let before = reader.candidate_ref_status(&branch).await?;
    let inherited = reader
        .candidate_record(&before, &namespace)
        .await
        .context("inherited")?;
    ensure!(
        inherited.staged.is_none()
            && inherited.row.unwrap().message.plain_text() == Some("inherited")
    );
    let original_base = candidate.base().to_owned();
    candidate
        .view()
        .put("proposal", &serde_json::json!(true))
        .await?;
    let parent = candidate.view().revision().await?;
    candidate.view().append(&name, "dream", "staged").await?;
    let selected = reader.candidate_ref_status(&branch).await?;
    let generation = candidate.owner_generation().map(str::to_owned);
    drop(candidate);
    if generation.is_some() {
        ensure!(
            reader
                .reattach_dream(creation, generation.as_deref(), &selected)
                .await
                .is_err()
        );
    }
    ensure!(
        writer
            .reattach_dream(Uuid::new_v4(), generation.as_deref(), &selected)
            .await
            .is_err()
    );
    ensure!(
        writer
            .reattach_dream(creation, generation.as_deref(), &before)
            .await
            .is_err()
    );
    candidate = writer
        .reattach_dream(creation, generation.as_deref(), &selected)
        .await?;
    ensure!(
        candidate.branch() == branch
            && candidate.view().revision().await? == selected.head.clone().unwrap()
    );
    let proof = reader
        .candidate_record(&selected, &namespace)
        .await
        .context("staged")?;
    ensure!(proof.row.as_ref().unwrap().message.plain_text() == Some("staged"));
    ensure!(
        proof.staged
            == Some(crate::StagedParent {
                base: original_base.clone(),
                parent
            })
    );
    ensure!(reader.revision().await? == original_base);
    ensure!(reader.candidate_ref_status(&branch).await? == selected);
    ensure!(writer.candidate_record(&selected, &namespace).await? == proof);
    ensure!(reader.candidate_record(&before, &namespace).await.is_err());
    let mut forged = selected.clone();
    forged.base = selected.head.clone();
    ensure!(reader.candidate_record(&forged, &namespace).await.is_err());
    let mut foreign = namespace.clone();
    foreign.history_scope = format!("project/{}", "b".repeat(64));
    ensure!(reader.candidate_record(&selected, &foreign).await.is_err());
    let mut unrelated = namespace.clone();
    unrelated.stream = MessageStream::Named {
        name: format!("{scope}/session/private"),
    };
    ensure!(
        reader
            .candidate_record(&selected, &unrelated)
            .await
            .is_err()
    );
    ensure!(
        candidate
            .view()
            .candidate_record(&selected, &namespace)
            .await
            .is_err()
    );
    for movement in 1..=crate::MAX_CANDIDATE_RECONCILIATIONS {
        writer.put("live", &serde_json::json!(movement)).await?;
        let from = candidate.view().revision().await?;
        let live = writer.revision().await?;
        let conflict = reader.candidate_ref_status(&branch).await?;
        ensure!(reader.candidate_record(&conflict, &namespace).await? == proof);
        candidate = candidate
            .reconcile_with_live(&from, &live)
            .await
            .context("merge")?
            .candidate
            .context("expected checked reconciliation")?;
        let merged = reader.candidate_ref_status(&branch).await?;
        ensure!(
            reader
                .candidate_record(&merged, &namespace)
                .await
                .context("merged record")?
                == proof
        );
        ensure!(reader.revision().await? == live);
    }
    candidate
        .view()
        .put("later", &serde_json::json!(true))
        .await?;
    let changed = reader.candidate_ref_status(&branch).await?;
    let displaced = reader.candidate_record(&changed, &namespace).await?;
    ensure!(displaced.row == proof.row && displaced.staged != proof.staged);
    candidate.abandon().await?;
    ensure!(reader.candidate_record(&changed, &namespace).await.is_err());
    Ok(())
}

#[tokio::test]
async fn managed_message_pages_are_read_only_and_scoped_to_the_selected_project() -> Result<()> {
    checked_owner_case("message inspection", async |writer, reader, _, _| {
        let project = writer.status().await?.project;
        let scope = MessageScope {
            namespace: MessageNamespace {
                history_scope: writer.history_scope(&project)?.into(),
                stream: MessageStream::Notes {
                    mode: Mode::Ifs,
                    owner: "first".into(),
                },
            },
            session_id: None,
        };
        let notes = format!("{}/ifs/identity/first/notes", scope.namespace.history_scope);
        for body in ["first note", "last note"] {
            writer.append(&notes, "note", body).await?;
        }
        let direction = MessageDirection::Older;
        let from = MessageStart::From {
            id: None,
            revision: None,
        };
        let first = writer
            .message_page(&scope, direction, from.clone(), 1)
            .await?;
        ensure!(
            first
                == reader
                    .message_page(&scope, direction, from.clone(), 1)
                    .await?
        );
        let id = &first.rows[0].id;
        let earlier = &first.snapshot.revision;
        let next = first.next.context("expected another row")?;
        let resume = MessageStart::Continue {
            cursor: next.clone(),
        };
        let mut wrong = scope.clone();
        wrong.session_id = Some("session".into());
        let mismatch = reader
            .message_page(&wrong, direction, resume.clone(), 1)
            .await
            .unwrap_err();
        ensure!(mismatch.downcast_ref() == Some(&MessageRefusal::Cursor));
        let mut foreign = scope.clone();
        foreign.namespace.history_scope = crate::store::temporary_scope();
        let mismatch = reader.lookup_message(&foreign, id, None).await.unwrap_err();
        ensure!(mismatch.downcast_ref() == Some(&MessageRefusal::Scope));
        let mut forged = next;
        forged.project = foreign.namespace.history_scope;
        let mismatch = reader
            .message_page(
                &scope,
                direction,
                MessageStart::Continue { cursor: forged },
                1,
            )
            .await
            .unwrap_err();
        ensure!(mismatch.downcast_ref() == Some(&MessageRefusal::Cursor));
        ensure!(reader.revision().await? == *earlier);

        let dream = writer.begin_candidate("preview").await?;
        let staged = dream.view();
        let mismatch = staged
            .message_page(&scope, direction, resume.clone(), 1)
            .await
            .unwrap_err();
        ensure!(mismatch.downcast_ref() == Some(&MessageRefusal::Cursor));
        let staged_page = staged.message_page(&scope, direction, from, 1).await?;
        ensure!(staged_page.snapshot.view == dream.branch() && staged_page.rows == first.rows);
        dream.abandon().await?;
        writer.forget_note(&notes, id.sequence).await?;
        let current = writer.revision().await?;
        let second = reader
            .message_page(&scope, direction, resume.clone(), 1)
            .await?;
        ensure!(second == writer.message_page(&scope, direction, resume, 1).await?);
        ensure!(
            second.next.is_none()
                && second.snapshot.historical
                && second.rows[0].message.plain_text() == Some("first note")
        );
        ensure!(reader.lookup_message(&scope, id, None).await?.row.is_none());
        let past = reader.lookup_message(&scope, id, Some(earlier)).await?;
        ensure!(past.snapshot.historical && past.row.as_ref() == first.rows.first());
        ensure!(reader.revision().await? == current);
        Ok(())
    })
    .await
}
