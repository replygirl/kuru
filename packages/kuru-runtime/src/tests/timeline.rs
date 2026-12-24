//! Verify the two opt-ins independently of built-in modes.
use super::{fixture_mode::*, *};
use kuru_memory::ReportSource;

fn reporter() -> Arc<Fake> {
    Fake::new(|r| {
        if drafting(r) {
            let (level, note) = match (current(r).as_str(), actor(r)) {
                ("before", "a") => (0.2, "a-first-private"),
                ("before", "b") => (1.0, "b-first-private"),
                ("after", "a") => (0.6, "a-second-private"),
                ("after", "b") => (0.4, "b-second-private"),
                ("single", "a") => (0.05, "a-alone"),
                _ => return answer("done"),
            };
            return answer("report").with_calls(vec![call(
                "state_report",
                json!({"activation":level,"note":note}),
            )]);
        }
        answer("done")
    })
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut *provider.requests.lock().unwrap())
}

fn can_see(r: &CompletionRequest, needle: &str) -> bool {
    r.instructions.contains(needle) || serde_json::to_string(&r.messages).unwrap().contains(needle)
}

#[tokio::test]
async fn fresh_reports_blend_only_with_completed_session_levels_and_withheld_text_stays_private()
-> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            crate::project_scope(project.path())?,
        )
        .await?;
        let memory = MemoryStore::open(options.clone()).await?;
        let mode = profile(&[
            ("memory.timeline", json!(["a"])),
            (
                "facing.source",
                json!({"report_with_recent":{"window":4,"weight":0.75}}),
            ),
            (
                "visibility.withhold",
                json!([{"id":"hold","actor":"a","source":{"kind":"timeline"},"from_turn":2}]),
            ),
        ])?;
        let provider = reporter();
        let mut h = open(&project, &memory, mode.clone(), provider.clone(), None).await?;
        let session = h.session.id.clone();
        assert!(h.state_timeline("missing", None, 1).await.is_err());
        let before = h.run("before").await?;
        assert_eq!(before.speaker, "b");
        let page = h.state_timeline("a", None, 1).await?;
        assert_eq!(page.rows.len(), 1);
        let initial = &page.rows[0].record;
        assert_eq!(initial.session_id, session);
        assert!(matches!(&initial.source,ReportSource::Turn(turn) if !turn.is_empty()));
        assert_eq!(initial.report.note, "a-first-private");
        assert!(initial.recorded_at_unix_ms > 0);
        take(&provider);
        h.shutdown(false).await?;
        drop(h);
        memory.close().await?;

        let memory = MemoryStore::open(options).await?;
        let mut h = open(&project, &memory, mode, provider.clone(), Some(&session)).await?;
        assert_eq!(
            memory
                .recent_activation(Mode::Freudian, "a", &session, 4)
                .await?,
            vec![0.2]
        );
        assert_eq!(h.run("after").await?.speaker, "b");
        let requests = take(&provider);
        assert!(
            requests
                .iter()
                .any(|r| actor(r) == "a" && r.instructions.contains("a-first-private"))
        );
        assert!(requests.iter().all(|r| !can_see(r, "b-first-private")));
        assert!(
            requests
                .iter()
                .filter(|r| actor(r) != "a")
                .all(|r| !can_see(r, "a-first-private"))
        );
        let page = h.state_timeline("a", None, 1).await?;
        assert_eq!(page.rows[0].record.report.note, "a-second-private");
        let cursor = page.next.unwrap();
        // B's high historical signal cannot replace a missing current report.
        assert_eq!(h.run("single").await?.speaker, "a");
        let requests = take(&provider);
        assert!(
            requests
                .iter()
                .all(|r| !can_see(r, "a-first-private") && !can_see(r, "a-second-private"))
        );
        let previous = h.state_timeline("a", Some(cursor), 1).await?;
        assert_eq!(previous.rows[0].record, *initial);
        assert!(previous.next.is_none());
        h.new_session().await?;
        assert_eq!(h.run("after").await?.speaker, "a");
        assert_eq!(h.state_timeline("a", None, 16).await?.rows.len(), 4);
        h.shutdown(false).await?;
        drop(h);
        memory.close().await
    }))
    .await
}

#[tokio::test]
async fn timeline_access_and_omission_are_independent_of_current_only_selection() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        use kuru_core::{ActorPhase, StateKeys};
        use kuru_memory::{TimedReport, report_value};
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let scope = crate::project_scope(project.path())?;
        let options =
            kuru_memory::test_support::warmed_open_options(data.path().to_owned(), scope.clone())
                .await?;
        let memory = MemoryStore::open(options).await?;
        let profile = profile(&[("memory.timeline", json!(["a"]))])?;
        let provider = reporter();
        let mut h = open(&project, &memory, profile, provider.clone(), None).await?;
        let keys = StateKeys::for_mode(&scope, Mode::Freudian);
        let reports = (1..=18)
            .map(|n| {
                TimedReport::now(
                    Mode::Freudian,
                    "a",
                    "another",
                    None,
                    StateReport {
                        activation: 0.3,
                        note: format!("earlier-{n:02}"),
                    },
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let messages = reports
            .iter()
            .map(TimedReport::message)
            .collect::<Result<Vec<_>>>()?;
        memory
            .checkpoint_session(
                &keys.report_timeline("a"),
                "another",
                &messages,
                &[(
                    keys.state_report("a"),
                    report_value("a", &reports.last().unwrap().report)?,
                )],
            )
            .await?;
        let read = |id| h.actor_memory(&memory, id, ActorPhase::Speak);
        assert_eq!(
            read("a").await?.own_reports().await?,
            (reports[2..].to_vec(), 2)
        );
        assert!(read("b").await?.own_reports().await.is_err());
        assert_eq!(h.run("before").await?.speaker, "b");
        let requests = take(&provider);
        assert!(
            requests
                .iter()
                .any(|r| actor(r) == "a" && can_see(r, "earlier-18"))
        );
        assert!(requests.iter().all(|r| !can_see(r, "earlier-01")));
        assert!(
            requests
                .iter()
                .filter(|r| actor(r) != "a")
                .all(|r| !can_see(r, "earlier-18"))
        );
        assert_eq!(h.run("after").await?.speaker, "a");
        assert_eq!(h.state_timeline("a", None, 32).await?.rows.len(), 20);
        h.shutdown(false).await?;
        drop(h);
        memory.close().await
    }))
    .await
}
