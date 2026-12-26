use super::*;
use kuru_core::Message;
use kuru_memory::WorkerOrigin;
use serde_json::json;

fn select(panel: &mut Panel, key: KeyCode) -> Option<Request> {
    let command = panel.key(KeyEvent::new(key, KeyModifiers::NONE))?;
    assert_eq!(command, "/workers");
    panel.request.take()
}

async fn show(harness: &mut Harness, inspection: Option<Request>) -> Result<Box<Panel>> {
    let outcome = dispatch_controlled(
        harness,
        &[],
        "/workers",
        &CancellationToken::new(),
        DispatchReviews {
            inspection,
            ..Default::default()
        },
    )
    .await?;
    let DispatchOutcome::Review(panel) = outcome else {
        anyhow::bail!("worker history must stay in a private panel")
    };
    Ok(panel)
}

#[test]
fn busy_worker_review_keeps_the_draft() {
    let mut view = crate::ui::tests::fixture();
    view.begin_operation();
    view.insert("/workers");
    assert!(view.submit_input().is_none());
    assert_eq!(view.input, "/workers");
    assert_eq!(view.queue.len(), 0);
    assert!(view.notice.is_some());
}

#[tokio::test]
async fn worker_review_keeps_the_selected_cut_and_refuses_session_changes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (_dir, mut harness, _) = crate::ui::runtime_tests::fixture().await;
        let scope = harness.workspace_project().scope();
        let mut empty = show(&mut harness, None).await?;
        assert!(empty.notice.contains("no worker"));
        assert_eq!(empty.help(), "Esc close");
        assert!(select(&mut empty, KeyCode::Enter).is_none());
        drop(empty);

        let source = WorkerOrigin {
            part: harness.topology.parts[0].id.clone(),
            turn_id: "turn".into(),
            ordinal: 1,
            parent: None,
        };
        let mut writer = harness
            .memory()
            .workers(&scope, &harness.session.id)?
            .start(source, "brief SUPPLIED")
            .await?;
        writer
            .checkpoint(
                &[
                    Message {
                        role: "assistant".into(),
                        blocks: vec![
                            ContentBlock::Text {
                                text: "internal answer".into(),
                            },
                            ContentBlock::ToolUse {
                                name: "file_read".into(),
                                id: "read".into(),
                                arguments: json!({"path": "example"}),
                                mcp: None,
                            },
                        ],
                    },
                    Message::tool_result("read", json!("private output"), false),
                    Message::tool_result("denied", json!({"denial": true}), true),
                ],
                None,
            )
            .await?;
        let mut index = show(&mut harness, None).await?;
        let mut events = harness.subscribe();
        let (host, _owner) = kuru_runtime::control::Host::new(&harness).await?;
        let mut observer = host.attach()?;
        let before = observer.snapshot();
        assert!(index.rows[0].label.contains("unconfirmed"));
        assert!(index.rows[0].label.contains("turn turn"));
        assert!(!index.rows[0].detail.contains("SUPPLIED"));
        assert!(select(&mut index, KeyCode::Right).is_none());
        let request = select(&mut index, KeyCode::Enter).context("no selection")?;
        writer
            .checkpoint(
                &[Message::text("assistant", "later")],
                Some(WorkerOutcome::Returned),
            )
            .await?;
        let mut record = show(&mut harness, Some(request.clone())).await?;
        assert!(record.context.contains("unconfirmed"));
        assert_eq!(record.rows.len(), 5);
        assert!(record.rows[0].detail.contains("SUPPLIED"));
        assert_eq!(record.rows[1].detail, "internal answer");
        assert!(record.rows[2].detail.contains("example"));
        assert!(record.rows[3].detail.contains("private output"));
        assert!(record.rows[4].detail.contains("denial"));
        assert!(!format!("{record:?}").contains("private output"));
        assert!(select(&mut record, KeyCode::Enter).is_none());
        let back = select(&mut record, KeyCode::Left).context("no return")?;
        assert!(
            show(&mut harness, Some(back)).await?.rows[0]
                .label
                .contains("unconfirmed")
        );
        assert!(
            show(&mut harness, None).await?.rows[0]
                .label
                .contains("returned")
        );

        let token = CancellationToken::new();
        token.cancel();
        let cancelled = Panel::open(
            &mut harness,
            commands::parse("/workers").unwrap(),
            Some(request.clone()),
            &token,
        )
        .await;
        assert!(matches!(cancelled.screen, Screen::Unavailable));
        let invalid = Panel::open(
            &mut harness,
            commands::parse("/workers other").unwrap(),
            None,
            &CancellationToken::new(),
        )
        .await;
        assert!(invalid.notice.contains("without arguments"));
        assert_eq!(before, observer.snapshot());
        assert!(!before.to_string().contains("SUPPLIED"));
        assert!(matches!(
            events.try_recv(),
            Err(tokio::sync::broadcast::error::TryRecvError::Empty)
        ));
        let mut view = crate::ui::tests::fixture();
        view.review = Some(record);
        view.select_session("changed".into());
        assert!(view.review.is_none());
        #[cfg(unix)]
        {
            // A checkout can be renamed while its native handle remains open.
            let replacement = tempfile::tempdir()?;
            let path = harness.workspace_project().workspace().to_owned();
            let moved = replacement.path().join("moved");
            tokio::fs::rename(&path, &moved).await?;
            tokio::fs::create_dir(&path).await?;
            let changed = show(&mut harness, Some(request.clone())).await;
            tokio::fs::rename(moved, &path).await?;
            assert!(matches!(changed?.screen, Screen::Unavailable));
        }
        Box::pin(harness.new_session()).await?;
        let stale = show(&mut harness, Some(request)).await?;
        assert!(matches!(stale.screen, Screen::Unavailable));
        assert!(stale.rows.is_empty());
        drop((writer, index));
        harness.shutdown(false).await
    })
    .await
}
