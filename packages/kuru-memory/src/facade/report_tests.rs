use super::managed_coverage_contract_tests::checked_owner_case;
use super::*;
use crate::{ReportSource, StateReport, TimedReport, decode_report, report_value};
use kuru_core::{Mode, StateKeys};

const MODE: Mode = Mode::Ifs;
const ID: &str = "A/é";

#[tokio::test]
async fn managed_report_timeline_survives_lost_append_and_removal_replies() -> Result<()> {
    checked_owner_case(
        "report timeline",
        async |writer, reader, project, claims| {
            let (view, driver) = writer.bind_project_driver(project).await?;
            claims
                .0
                .lock()
                .unwrap()
                .push((view.clone(), driver.clone()));
            driver
                .select(crate::SessionDriverTarget::Absent("first".into()))
                .await?;
            timeline_case(&view, reader, true).await
        },
    )
    .await
}

#[tokio::test]
async fn local_report_timeline_keeps_historical_receipts() -> Result<()> {
    crate::test_support::closing(async {
        let writer = MemoryStore::temporary().await?;
        timeline_case(&writer, &writer, false).await
    })
    .await
}

async fn write(writer: &MemoryStore, keys: &StateKeys, record: &TimedReport) -> Result<()> {
    writer
        .checkpoint_session(
            &keys.report_timeline(ID),
            &record.session_id,
            &[record.message()?],
            &[(keys.state_report(ID), report_value(ID, &record.report)?)],
        )
        .await
}

async fn lose(writer: &MemoryStore, operation: impl Future<Output = Result<()>>) -> Result<()> {
    let barrier = crate::test_support::ReplyBarrier::default();
    writer.fixture_pause_next_service_reply(&barrier).await?;
    tokio::select! {
        () = barrier.wait_replied() => {},
        early = operation => bail!("operation escaped reply barrier: {early:?}"),
    }
    ensure!(writer.reconcile().await? == Some(true));
    Ok(())
}

async fn timeline_case(writer: &MemoryStore, reader: &MemoryStore, managed: bool) -> Result<()> {
    let project = writer.status().await?.project;
    let history = writer.history_scope(&project)?;
    let keys = StateKeys::for_mode(history, MODE);
    let key = keys.state_report(ID);
    let old = StateReport {
        activation: 0.5,
        note: "Legacy current".into(),
    };
    writer.put(&key, &report_value(ID, &old)?).await?;
    ensure!(
        reader
            .report_page(history, MODE, ID, None, 4)
            .await?
            .rows
            .is_empty()
    );
    let mut records = Vec::new();
    for (session, turn) in [
        ("first", Some("one")),
        ("first", Some("two")),
        (if managed { "first" } else { "second" }, None),
    ] {
        let record = TimedReport::now(
            MODE,
            ID,
            session,
            turn,
            StateReport {
                activation: 0.6,
                note: turn.unwrap_or("outside a turn").into(),
            },
        )?;
        if managed && turn == Some("two") {
            lose(writer, write(writer, &keys, &record)).await?;
        } else {
            write(writer, &keys, &record).await?;
        }
        records.push(record);
    }
    ensure!(matches!(records[2].source, ReportSource::Operation(_)));
    let inspect = |cursor| reader.report_page(history, MODE, ID, cursor, 1);
    let last = inspect(None).await?;
    ensure!(last.rows[0].record == records[2]);
    let latest = last.rows[0].sequence;
    let next = last.next.context("older reports missing")?;
    ensure!(
        reader
            .report_page(history, MODE, "other", Some(next.clone()), 1)
            .await
            .is_err()
    );
    ensure!(
        reader
            .report_page(history, MODE, ID, None, 0)
            .await
            .is_err()
    );
    let middle = inspect(Some(next.clone())).await?;
    ensure!(middle.rows[0].record == records[1]);
    let oldest = inspect(middle.next).await?;
    ensure!(oldest.rows[0].record == records[0] && oldest.next.is_none());
    ensure!(
        reader
            .recent_activation(MODE, ID, "first", 2)
            .await?
            .is_empty()
    );
    ensure!(
        reader
            .recent_activation(MODE, ID, "first", 0)
            .await
            .is_err()
    );
    let before = reader
        .get_versioned(&key)
        .await?
        .context("current missing")?;
    if managed {
        ensure!(reader.forget_report(MODE, ID, latest).await.is_err());
    }
    let refused = writer
        .forget_report(MODE, "other", latest)
        .await
        .unwrap_err();
    ensure!(
        refused.downcast_ref() == Some(&crate::HistoryRefusal::MissingRecord),
        "wrong identity was not a definite refusal: {refused:#}"
    );
    ensure!(
        writer
            .forget_report(Mode::Jungian, ID, latest)
            .await
            .is_err()
    );
    writer
        .forget_report(MODE, ID, middle.rows[0].sequence)
        .await?;
    ensure!(reader.get_versioned(&key).await? == Some(before.clone()));
    if managed {
        lose(writer, writer.forget_report(MODE, ID, latest)).await?;
    } else {
        writer.forget_report(MODE, ID, latest).await?;
    }
    let repaired = reader
        .get_versioned(&key)
        .await?
        .context("current not repaired")?;
    ensure!(repaired.version > before.version);
    ensure!(decode_report(&keys, &key, repaired.value)?.1 == Some(records[0].report.clone()));
    let revision = reader.revision().await?;
    ensure!(writer.forget_report(MODE, ID, latest).await.is_err());
    ensure!(reader.revision().await? == revision);
    writer
        .forget_report(MODE, ID, oldest.rows[0].sequence)
        .await?;
    let absent = reader
        .get_versioned(&key)
        .await?
        .context("state version lost")?;
    ensure!(
        absent.version > repaired.version && decode_report(&keys, &key, absent.value)?.1.is_none()
    );
    ensure!(inspect(None).await?.rows.is_empty());
    let evidence = inspect(Some(next)).await?;
    ensure!(evidence.snapshot.historical && evidence.rows[0].record == records[1]);
    write(writer, &keys, &records[2]).await?;
    ensure!(
        reader
            .get_versioned(&key)
            .await?
            .context("new state missing")?
            .version
            > absent.version
    );
    writer.put(&key, &report_value(ID, &old)?).await?;
    let row = inspect(None).await?;
    ensure!(
        writer
            .forget_report(MODE, ID, row.rows[0].sequence)
            .await
            .is_err()
    );
    ensure!(inspect(None).await?.rows[0].sequence == row.rows[0].sequence);
    Ok(())
}
