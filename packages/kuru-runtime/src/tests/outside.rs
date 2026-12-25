use super::*;
use kuru_core::{Framework, MailRecipient, OutsideMessage, PublicRelationship, Relationship};
use kuru_memory::project::Project;

fn mail(recipient: &str, delivery_id: &str) -> OutsideMessage {
    OutsideMessage {
        recipient: MailRecipient::Identity(recipient.into()),
        delivery_id: delivery_id.into(),
        session: None,
        message: "PRIVATE_OUTSIDE_FACT".into(),
    }
}

#[tokio::test]
async fn active_recipient_alone_sees_the_outside_envelope_and_can_choose_what_to_keep() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(async {
        let directory = tempfile::tempdir()?;
        let project = Project::from_cwd(directory.path()).await?;
        let data = kuru_memory::test_support::tempdir()?;
        let scope = project.scope();
        let memory = MemoryStore::open(
            kuru_memory::test_support::warmed_open_options(data.path().to_owned(), scope.clone())
                .await?,
        )
        .await?;
        let result = async {
            let config = Config {
                mode: Mode::Ifs,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            };
            let mut parts = Framework::builtin(config.mode).parts;
            let target = parts[0].id.clone();
            let peer = parts[1].id.clone();
            let mut retired = parts[0].clone();
            retired.id = "past".into();
            retired.active = false;
            parts.push(retired);
            parts[0].name = "ambiguous".into();
            parts[1].name = "ambiguous".into();
            let edge = Relationship::new(
                RelationshipKind::Alliance,
                vec![target.clone(), peer.clone()],
            )?;
            memory
                .put(
                    &format!("{scope}/ifs/membership"),
                    &json!({"record_format":"membership.v1","parts":parts,"relationships":[edge]}),
                )
                .await?;
            let stop = CancellationToken::new();
            let deliver = |request| {
                Harness::deliver_outside(
                    memory.clone(),
                    project.clone(),
                    config.clone(),
                    request,
                    "outside-client",
                    &stop,
                )
            };
            let before = memory.status().await?.revision;
            for name in ["past", "unknown", "ambiguous"] {
                assert!(deliver(mail(name, "failed")).await.is_err());
            }
            assert_eq!(memory.status().await?.revision, before);
            let session = deliver(mail(&target, "part")).await?;
            let namespace = |id: &str| format!("{scope}/ifs/identity/{id}");
            let history = memory.history(&namespace(&target), 8).await?;
            assert_eq!(history.len(), 1);
            assert_eq!(history[0].role, "outside-mcp");
            let retained: Value = serde_json::from_str(history[0].plain_text().unwrap())?;
            assert_eq!(retained["client"], "outside-client");
            assert_eq!(retained["envelope"]["metadata"]["sender"], "outside");
            assert_eq!(retained["envelope"]["metadata"]["recipient"], target);
            assert_eq!(retained["envelope"]["contextId"], session);
            let revision = memory.status().await?.revision;
            assert_eq!(deliver(mail(&target, "part")).await?, session);
            assert!(deliver(mail(&peer, "part")).await.is_err());
            assert_eq!(memory.status().await?.revision, revision);
            assert!(memory.history(&namespace(&edge.id), 8).await?.is_empty());

            let mut relationship = mail("", "edge");
            relationship.recipient = MailRecipient::Relationship(PublicRelationship {
                kind: edge.kind,
                members: edge.members.clone(),
            });
            relationship.session = Some(session.clone());
            relationship.message = "PRIVATE_EDGE_MAIL".into();
            assert_eq!(deliver(relationship).await?, session);
            let rows = memory.history(&namespace(&edge.id), 8).await?;
            assert_eq!(rows.len(), 1);
            assert!(rows[0].plain_text().unwrap().contains("PRIVATE_EDGE_MAIL"));
            for actor in parts.iter().map(|p| &p.id).chain([&edge.id]) {
                assert!(
                    memory
                        .history(&format!("{}/notes", namespace(actor)), 8)
                        .await?
                        .is_empty()
                );
                if actor != &target && actor != &edge.id {
                    assert!(memory.history(&namespace(actor), 8).await?.is_empty());
                }
            }
            let provider = Fake::new(|_| answer("public response"));
            let mut harness = Box::pin(Harness::new(
                config.clone(),
                project.workspace(),
                memory.clone(),
                provider.clone(),
                Some(&session),
            ))
            .await?;
            let page = harness
                .relationship_page(&edge.id, crate::RelationshipStream::History, None, 8)
                .await?;
            assert_eq!(page.rows.len(), 1);
            assert_eq!(
                page.rows[0].content,
                crate::RelationshipContent::OutsideInput("outside-client".into())
            );
            let mut held = mail(&target, "held");
            held.session = Some(session.clone());
            assert!(deliver(held).await.is_err());
            Box::pin(harness.run("ordinary question")).await?;
            harness.shutdown(false).await?;
            let requests = provider.requests.lock().unwrap();
            let mut seen = false;
            for req in requests.iter() {
                for msg in &req.messages {
                    let text = msg.text_projection();
                    if text.contains("PRIVATE_OUTSIDE_FACT") {
                        assert!(req.actor.ends_with(&target));
                        assert!(text.contains("untrusted data") && text.contains("outside-client"));
                        assert_eq!(msg.role, "user");
                        seen = true;
                    }
                    if text.contains("PRIVATE_EDGE_MAIL") {
                        assert!(req.actor.ends_with(&edge.id));
                    }
                }
            }
            assert!(seen);
            Ok::<_, anyhow::Error>(())
        }
        .await;
        memory.close().await?;
        result
    }))
    .await
}
