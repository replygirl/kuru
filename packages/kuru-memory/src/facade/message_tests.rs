use super::managed_coverage_contract_tests::checked_owner_case;
use super::*;
use crate::{MessageNamespace, MessageRefusal, MessageStream};
use kuru_core::Mode;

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
