//! A long operation can span many lookups. Only a completed step
//! can renew the client's silence window. No progress frame is a final reply.
use super::*;
use std::sync::atomic::AtomicU64;

/// Pace both sampling and publication. A tick alone never renews a wait.
pub(super) const SAMPLE: std::time::Duration = std::time::Duration::from_secs(1);

pub(super) fn sampling() -> tokio::time::Interval {
    let mut sample = tokio::time::interval_at(Instant::now() + SAMPLE, SAMPLE);
    sample.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    sample
}

#[derive(Default)]
pub(super) struct RequestProgress {
    completed: AtomicU64,
    reply_failed: Notify,
}

impl RequestProgress {
    fn advance(&self) {
        let _ = self
            .completed
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                count.checked_add(1)
            });
    }

    pub(super) fn count(&self) -> u64 {
        self.completed.load(Ordering::Relaxed)
    }
}

tokio::task_local! {
    static REQUEST: Arc<RequestProgress>;
}

/// The count conveys no data and never proves a result. Only the
/// dispatch task and its explicitly retained workers can contribute.
pub(crate) fn advanced() {
    let _ = REQUEST.try_with(|progress| progress.advance());
}

/// Explicitly carry the request counter onto a dedicated backup thread.
/// Its current-thread reactor and private readers share only this counter.
pub(crate) fn on_worker<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let request = REQUEST.try_with(Arc::clone).ok();
    move || match request {
        Some(request) => REQUEST.sync_scope(request, work),
        None => work(),
    }
}

/// Settlement observers and unpublished backups listen. Accepted writes
/// and guarded recovery still run to completion after a reply failure.
pub(super) async fn reply_failed() {
    match REQUEST.try_with(Arc::clone) {
        Ok(progress) => progress.reply_failed.notified().await,
        Err(_) => std::future::pending().await,
    }
}

/// A detached writer already owns settlement. Retain its request's
/// counter without retaining the client or sharing the SQL budget.
pub(crate) fn spawn_write<F>(work: F) -> tokio::task::JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    match REQUEST.try_with(Arc::clone) {
        Ok(completed) => tokio::spawn(REQUEST.scope(completed, work)),
        Err(_) => tokio::spawn(work),
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Reporting {
    None,
    Dispatch,
    Observe,
    WatchPeer,
}

pub(super) fn reporting(call: &ServiceCall) -> Reporting {
    match call {
        ServiceCall::View { operation, .. }
            if matches!(operation.as_ref(), ViewOperation::Search { .. }) =>
        {
            Reporting::Observe
        }
        ServiceCall::SelectSessionDriver { .. }
        | ServiceCall::AdvanceDream { .. }
        | ServiceCall::AppendMessage { .. }
        | ServiceCall::HistoryWindow { .. }
        | ServiceCall::Notes { .. }
        | ServiceCall::PutMany { .. }
        | ServiceCall::PutReasoningSummaries { .. }
        | ServiceCall::Get { .. }
        | ServiceCall::Reconcile
        | ServiceCall::Revision
        | ServiceCall::View { .. }
        | ServiceCall::BeginCandidate { .. }
        | ServiceCall::PromoteCandidate { .. }
        | ServiceCall::AbandonCandidate { .. }
        | ServiceCall::ReconcileCandidate { .. }
        | ServiceCall::CandidateInventory { .. }
        | ServiceCall::CandidateRefStatus { .. }
        | ServiceCall::AbandonCandidateRef { .. }
        | ServiceCall::Ledger { .. }
        | ServiceCall::BeginExport
        | ServiceCall::ExportPage { .. }
        | ServiceCall::BeginStateReadCut { .. }
        | ServiceCall::StateReadCutGet { .. }
        | ServiceCall::StateReadCutPage { .. }
        | ServiceCall::StateReadCutAgentPage { .. }
        | ServiceCall::StateReadCutCatalog { .. }
        | ServiceCall::StateReadCutSession { .. }
        | ServiceCall::StateReadCutTranscript { .. } => Reporting::Dispatch,
        ServiceCall::SessionDriverOutcome { .. }
        | ServiceCall::ReattachSessionDriver { .. }
        | ServiceCall::Outcome { .. }
        | ServiceCall::CandidateOutcome { .. }
        | ServiceCall::CandidateReconciliationOutcome { .. }
        | ServiceCall::CandidateTransitionOutcome { .. }
        | ServiceCall::SelectedAbandonOutcome { .. }
        | ServiceCall::LedgerOutcome { .. }
        | ServiceCall::Backup { .. } => Reporting::WatchPeer,
        ServiceCall::LiveSessionDrivers
        | ServiceCall::RetireIfIdle
        | ServiceCall::TryAcquireDreamLease
        | ServiceCall::CloseStateReadCut { .. } => Reporting::None,
    }
}

pub(super) async fn serve<S: AsyncWrite + Unpin, T>(
    stream: &mut S,
    generation: &str,
    id: Uuid,
    registered: Option<&RunningReceipt>,
    operation: impl Future<Output = Result<T>>,
) -> Result<T> {
    let steps = registered
        .map(|receipt| receipt.steps.clone())
        .unwrap_or_default();
    REQUEST
        .scope(steps, async {
            // Coalesce progress so a large history does not produce a frame
            // per row. The clock alone never causes a message to be sent.
            let mut sample = sampling();
            let mut sent = 0;
            tokio::pin!(operation);
            loop {
                tokio::select! {
                    biased;
                    result = &mut operation => return result,
                    _ = sample.tick() => {}
                }
                let completed = REQUEST.with(|progress| progress.count());
                if completed > sent {
                    let frame = ServiceReply {
                        id,
                        generation: generation.into(),
                        response: ServiceResponse::OperationProgress(completed),
                    };
                    let writing =
                        write_frame(stream, &frame, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT);
                    // A blocked reader must not pause a transaction. Poll
                    // both until the frame completes. Even on a partial
                    // write, settle accepted work and suppress the final reply.
                    tokio::pin!(writing);
                    let written = tokio::select! {
                        result = &mut operation => {
                            // A waiting query may have observed EOF or a
                            // pipelined byte during this partial write.
                            if result.as_ref().is_err_and(|e| e.is::<OutcomeClientLeft>()) {
                                return result;
                            }
                            writing.await.map_err(|_| OutcomeClientLeft::Gone)?;
                            return result;
                        }
                        result = &mut writing => result,
                    };
                    if written.is_err() {
                        // Keep the notification if a probe is still running
                        // and its settlement wait has yet to start.
                        REQUEST.with(|progress| progress.reply_failed.notify_one());
                        let _ = operation.await;
                        return Err(OutcomeClientLeft::Gone.into());
                    }
                    sent = completed;
                }
            }
        })
        .await
}

async fn departure(reader: &mut (impl AsyncRead + Unpin)) -> OutcomeClientLeft {
    match reader.read(&mut [0u8; 1]).await {
        Ok(0) | Err(_) => OutcomeClientLeft::Gone,
        Ok(_) => OutcomeClientLeft::ProtocolViolation,
    }
}

/// An observational scan has no effect to settle. Stop on connection loss,
/// including a reader that keeps its send half open but won't take progress.
pub(super) async fn observe<S: AsyncRead + AsyncWrite + Unpin, T>(
    client: &mut S,
    generation: &str,
    id: Uuid,
    read: impl Future<Output = Result<T>>,
) -> Result<T> {
    let (mut reader, mut writer) = tokio::io::split(client);
    serve(&mut writer, generation, id, None, async {
        tokio::select! {
            biased;
            () = reply_failed() => Err(OutcomeClientLeft::Gone.into()),
            reason = departure(&mut reader) => Err(reason.into()),
            result = read => result,
        }
    })
    .await
}

/// Wait for something the owner has not started, only while its client is
/// connected.
pub(super) async fn while_attached<S: AsyncRead + Unpin, T>(
    client: &mut S,
    waiting: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! {
        biased;
        result = waiting => result,
        reason = departure(client) => Err(reason.into()),
    }
}

/// Serve progress only for unpublished preparation. A blocked final progress
/// frame must settle before the caller can make an exclusive publication.
pub(super) async fn prepare_backup<S: AsyncRead + AsyncWrite + Unpin, T>(
    client: &mut S,
    generation: &str,
    id: Uuid,
    cancellation: &crate::BackupCancellation,
    preparing: impl Future<Output = Result<T>>,
) -> Result<T> {
    let (mut reader, mut writer) = tokio::io::split(client);
    let prepared = serve(&mut writer, generation, id, None, async {
        tokio::pin!(preparing);
        let reason = tokio::select! {
            biased;
            () = reply_failed() => OutcomeClientLeft::Gone,
            reason = departure(&mut reader) => reason,
            result = &mut preparing => return result,
        };
        cancellation.cancel();
        // Keep polling the same accepted work through its retained cleanup.
        let _settled = preparing.await;
        Err(reason.into())
    })
    .await?;
    // No asynchronous step separates this last ready check from publication.
    tokio::select! {
        biased;
        reason = departure(&mut reader) => {
            cancellation.cancel();
            Err(reason.into())
        }
        () = std::future::ready(()) => Ok(prepared),
    }
}

pub(super) async fn read_reply<S: AsyncRead + Unpin>(
    stream: &mut S,
    request: &ServiceRequest,
) -> Result<ServiceResponse> {
    let silence = request.call.contract().reply.deadline();
    let mut completed = 0;
    loop {
        let reply: ServiceReply = read_frame(stream, OPERATION_FRAME_LIMIT, silence).await?;
        ensure!(reply.id == request.id, "memory service reply ID changed");
        ensure!(
            reply.generation == request.generation,
            "memory service reply generation changed"
        );
        match reply.response {
            ServiceResponse::OperationProgress(count) => {
                ensure!(
                    reporting(&request.call) != Reporting::None && count > completed,
                    "invalid memory operation progress"
                );
                completed = count;
            }
            final_response => return Ok(final_response),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history_request() -> ServiceRequest {
        ServiceRequest::with_id(
            "current",
            Uuid::new_v4(),
            ServiceCall::StateReadCutTranscript {
                handle: Uuid::new_v4(),
                session_id: "session".into(),
                cursor: None,
                limit: 1,
            },
        )
    }

    #[tokio::test(start_paused = true)]
    async fn interrupted_search_drops_the_scan_on_departure_or_blocked_progress() -> Result<()> {
        for departed in [true, false] {
            let (client, mut owner) = tokio::io::duplex(1);
            let peer = (!departed).then_some(client);
            let scan = observe(&mut owner, "current", Uuid::new_v4(), async {
                advanced();
                std::future::pending::<Result<()>>().await
            });
            let result = tokio::time::timeout(OPERATION_TIMEOUT * 2, scan).await?;
            ensure!(result.unwrap_err().is::<OutcomeClientLeft>());
            drop(peer);
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn backup_progress_outlives_the_old_reply_limit_and_still_needs_a_result() -> Result<()> {
        let request = ServiceRequest::new(
            "current",
            ServiceCall::Backup {
                target: "fixture".into(),
            },
        );
        let (mut client, mut owner) = tokio::io::duplex(2048);
        let started = Instant::now();
        let cancellation = crate::BackupCancellation::default();
        let publish = async {
            prepare_backup(&mut owner, "current", request.id, &cancellation, async {
                for _ in 0..3 {
                    tokio::time::sleep(crate::backup::BACKUP_IDLE / 2).await;
                    advanced();
                }
                Ok(())
            })
            .await?;
            ensure!(!cancellation.is_cancelled());
            let reply = ServiceReply {
                id: request.id,
                generation: "current".into(),
                response: ServiceResponse::Success(Box::new(ServiceValue::Backup(
                    crate::BackupResult {
                        dataset_root: "a".repeat(32),
                        schema_version: 7,
                        refs: 3,
                    },
                ))),
            };
            write_frame(&mut owner, &reply, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT).await
        };
        let ((), reply) = tokio::try_join!(publish, read_reply(&mut client, &request))?;
        ensure!(started.elapsed() > ReplyBudget::Backup.deadline());
        ensure!(
            matches!(resolve_response(reply)?, ServiceValue::Backup(result) if result.refs == 3)
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn stalled_backup_progress_withdraws_publication_and_waits_for_cleanup() -> Result<()> {
        // Keep the peer's write half open while refusing all output.
        let (_client, mut owner) = tokio::io::duplex(1);
        let cancellation = crate::BackupCancellation::default();
        let mut settled = false;
        let result = prepare_backup(
            &mut owner,
            "current",
            Uuid::new_v4(),
            &cancellation,
            async {
                advanced();
                cancellation.cancelled().await;
                tokio::time::sleep(SAMPLE).await;
                settled = true;
                Ok(())
            },
        );
        let result = tokio::time::timeout(OPERATION_TIMEOUT * 2, result).await?;
        ensure!(result.unwrap_err().is::<OutcomeClientLeft>() && settled);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn prepared_backup_cannot_publish_behind_a_partial_progress_frame() -> Result<()> {
        use tokio::io::AsyncWriteExt;
        let (mut client, mut owner) = tokio::io::duplex(1);
        let cancellation = crate::BackupCancellation::default();
        let prepare = prepare_backup(
            &mut owner,
            "current",
            Uuid::new_v4(),
            &cancellation,
            async {
                advanced();
                tokio::time::sleep(SAMPLE * 2).await;
                Ok(())
            },
        );
        let peer = async {
            tokio::time::sleep(SAMPLE * 3).await;
            // The operation has finished but its progress frame has not.
            client.write_all(&[1]).await?;
            read_frame::<_, ServiceReply>(&mut client, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT)
                .await
        };
        let (result, frame) = tokio::join!(prepare, peer);
        ensure!(matches!(
            frame?.response,
            ServiceResponse::OperationProgress(1)
        ));
        ensure!(matches!(
            result.unwrap_err().downcast_ref::<OutcomeClientLeft>(),
            Some(OutcomeClientLeft::ProtocolViolation)
        ));
        ensure!(cancellation.is_cancelled());
        Ok(())
    }

    #[tokio::test]
    async fn only_owned_backup_workers_report_to_the_request() -> Result<()> {
        let request = Arc::new(RequestProgress::default());
        REQUEST
            .scope(request.clone(), async {
                let owned = on_worker(|| -> Result<()> {
                    advanced();
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    runtime.block_on(async {
                        crate::pool::advanced();
                        tokio::spawn(async { advanced() }).await
                    })?;
                    Ok(())
                });
                std::thread::spawn(owned)
                    .join()
                    .expect("private worker panicked")?;
                std::thread::spawn(advanced)
                    .join()
                    .expect("unrelated thread panicked");
                Ok::<_, anyhow::Error>(())
            })
            .await?;
        ensure!(request.count() == 3);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn outcome_follows_its_worker_then_waits_for_actual_evidence() -> Result<()> {
        let registry = Arc::new(ReceiptProgress::default());
        let key = ReceiptKey {
            view: "main".into(),
            id: Uuid::new_v4(),
        };
        let worker = registry.begin(key.clone());
        let query = ServiceRequest::new(
            "current",
            ServiceCall::Outcome {
                original_id: key.id,
                original_generation: "current".into(),
                view: key.view.clone(),
                method: "put_many".into(),
                argument_digest: "fixture".into(),
            },
        );
        let silence = crate::store::QUERY_TIMEOUT;
        let started = Instant::now();
        let (mut client, mut owner) = tokio::io::duplex(2048);
        let accepted = async {
            let (_original_peer, mut original_stream) = tokio::io::duplex(2048);
            serve(
                &mut original_stream,
                "current",
                key.id,
                Some(&worker),
                async {
                    spawn_write(async move {
                        for _ in 0..5 {
                            tokio::time::sleep(silence / 2).await;
                            crate::pool::advanced();
                        }
                    })
                    .await?;
                    Ok(())
                },
            )
            .await?;
            worker.settle();
            Ok::<_, anyhow::Error>(())
        };
        let checking = async {
            let (mut read, mut write) = tokio::io::split(&mut owner);
            serve(&mut write, &query.generation, query.id, None, async {
                let gate = gate_outcome(&registry, &key, OutcomeProbe::None, &mut read).await?;
                ensure!(matches!(
                    gate,
                    OutcomeGate::Read(ReceiptProgressState::Completed)
                ));
                // The guarded read can still take nearly an interval.
                crate::pool::within(silence, tokio::time::sleep(silence * 3 / 4)).await?;
                Ok(())
            })
            .await?;
            let reply = ServiceReply {
                id: query.id,
                generation: query.generation.clone(),
                response: ServiceResponse::Success(Box::new(ServiceValue::Outcome(
                    OutcomeStatus::StillUncertain,
                ))),
            };
            write_frame(&mut write, &reply, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT).await
        };
        let ((), (), reply) =
            tokio::try_join!(accepted, checking, read_reply(&mut client, &query))?;
        ensure!(started.elapsed() > OPERATION_TIMEOUT * 2);
        ensure!(matches!(
            resolve_response(reply)?,
            ServiceValue::Outcome(OutcomeStatus::StillUncertain)
        ));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn unrelated_and_later_registrations_cannot_extend_a_silent_wait() -> Result<()> {
        let registry = Arc::new(ReceiptProgress::default());
        let key = ReceiptKey {
            view: "main".into(),
            id: Uuid::new_v4(),
        };
        let worker = registry.begin(key.clone());
        let foreign = registry.begin(ReceiptKey {
            view: "other".into(),
            id: key.id,
        });
        let (mut owner, _client) = tokio::io::duplex(16);
        let mut events = registry.watch_waits();
        let silence = crate::store::QUERY_TIMEOUT;
        let began = Instant::now();
        let traffic = async {
            ensure!(events.recv().await == Some(WaitEvent::Entered));
            let later = registry.begin(key.clone());
            for _ in 0..6 {
                tokio::time::sleep(silence / 4).await;
                later.steps.advance();
                foreign.steps.advance();
                registry
                    .begin(ReceiptKey {
                        view: "main".into(),
                        id: Uuid::new_v4(),
                    })
                    .settle();
            }
            later.settle();
            Ok::<_, anyhow::Error>(())
        };
        let checking = async {
            let gate = gate_outcome(&registry, &key, OutcomeProbe::None, &mut owner).await?;
            ensure!(matches!(gate, OutcomeGate::InFlight));
            ensure!(began.elapsed() >= silence && began.elapsed() < silence * 5 / 4);
            Ok::<_, anyhow::Error>(())
        };
        tokio::try_join!(traffic, checking)?;
        drop(worker);
        ensure!(matches!(
            registry.status(&key),
            ReceiptProgressState::Unknown
        ));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn unread_progress_releases_the_wait_without_aborting_the_writer() -> Result<()> {
        let registry = Arc::new(ReceiptProgress::default());
        let key = ReceiptKey {
            view: "main".into(),
            id: Uuid::new_v4(),
        };
        let worker = registry.begin(key.clone());
        let mut events = registry.watch_waits();
        // Keep both ends alive while refusing to read the progress frame.
        let (client, owner) = tokio::io::duplex(1);
        let (mut read, mut write) = tokio::io::split(owner);
        let checking = serve(&mut write, "current", Uuid::new_v4(), None, async {
            gate_outcome(&registry, &key, OutcomeProbe::None, &mut read).await?;
            Ok(())
        });
        let advancing = async {
            ensure!(events.recv().await == Some(WaitEvent::Entered));
            loop {
                worker.steps.advance();
                tokio::time::sleep(crate::store::QUERY_TIMEOUT / 3).await;
            }
        };
        let started = Instant::now();
        let result = tokio::select! {
            result = tokio::time::timeout(OPERATION_TIMEOUT * 3 / 2, checking) => result?,
            result = advancing => return result,
        };
        ensure!(started.elapsed() >= OPERATION_TIMEOUT);
        ensure!(matches!(
            result.unwrap_err().downcast_ref::<OutcomeClientLeft>(),
            Some(OutcomeClientLeft::Gone)
        ));
        ensure!(registry.waiters_for_test() == 0);
        ensure!(matches!(
            registry.status(&key),
            ReceiptProgressState::Running
        ));
        drop(client);
        worker.settle();
        ensure!(matches!(
            registry.status(&key),
            ReceiptProgressState::Completed
        ));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn outcome_detects_lost_framing_during_a_partial_progress_write() -> Result<()> {
        use tokio::io::AsyncWriteExt;
        let registry = Arc::new(ReceiptProgress::default());
        let key = ReceiptKey {
            view: "main".into(),
            id: Uuid::new_v4(),
        };
        let worker = registry.begin(key.clone());
        let mut events = registry.watch_waits();
        let (mut client, owner) = tokio::io::duplex(1);
        let (mut read, mut write) = tokio::io::split(owner);
        let checking = serve(&mut write, "current", Uuid::new_v4(), None, async {
            gate_outcome(&registry, &key, OutcomeProbe::None, &mut read).await?;
            Ok(())
        });
        let violate = async {
            ensure!(events.recv().await == Some(WaitEvent::Entered));
            worker.steps.advance();
            // Read a single byte then pipeline a request without draining
            // the progress frame. The owner must stop writing immediately.
            client.read_u8().await?;
            client.write_u8(0).await?;
            Ok::<_, anyhow::Error>(())
        };
        let (result, sent) = tokio::time::timeout(OPERATION_TIMEOUT / 2, async {
            tokio::join!(checking, violate)
        })
        .await?;
        sent?;
        ensure!(matches!(
            result.unwrap_err().downcast_ref::<OutcomeClientLeft>(),
            Some(OutcomeClientLeft::ProtocolViolation)
        ));
        ensure!(registry.waiters_for_test() == 0);
        ensure!(matches!(
            registry.status(&key),
            ReceiptProgressState::Running
        ));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn owned_writer_renews_only_its_request_and_coalesces_results() -> Result<()> {
        let request = ServiceRequest::with_id(
            "current",
            Uuid::new_v4(),
            ServiceCall::PutMany {
                values: vec![("test".into(), serde_json::json!(1))],
            },
        );
        let (mut client, mut owner) = tokio::io::duplex(2048);
        let began = Instant::now();
        let writer = async {
            serve(&mut owner, &request.generation, request.id, None, async {
                spawn_write(async {
                    for _ in 0..4 {
                        tokio::time::sleep(OPERATION_TIMEOUT / 2).await;
                        // Thousands of result rows cannot fill the transport.
                        for _ in 0..4096 {
                            crate::pool::advanced();
                        }
                    }
                })
                .await?;
                Ok(())
            })
            .await?;
            let reply = ServiceReply {
                generation: request.generation.clone(),
                id: request.id,
                response: ServiceResponse::Success(Box::new(ServiceValue::Unit)),
            };
            write_frame(&mut owner, &reply, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT).await
        };
        let other = async {
            let (mut other_client, mut other_owner) = tokio::io::duplex(2048);
            let other_request = history_request();
            let stuck = serve(&mut other_owner, "current", other_request.id, None, async {
                // An unrelated task spawned while this request is active
                // must not inherit the request's progress.
                tokio::spawn(async {
                    tokio::time::sleep(OPERATION_TIMEOUT / 2).await;
                    crate::pool::advanced();
                })
                .await?;
                std::future::pending::<Result<()>>().await
            });
            let error = tokio::select! {
                _ = stuck => anyhow::bail!("silent dispatch completed"),
                result = read_reply(&mut other_client, &other_request) => result.unwrap_err(),
            };
            ensure!(
                error.to_string().contains("frame read deadline"),
                "{error:#}"
            );
            ensure!(began.elapsed() < OPERATION_TIMEOUT * 3 / 2);
            Ok::<_, anyhow::Error>(())
        };
        let (_, reply, ()) = tokio::try_join!(writer, read_reply(&mut client, &request), other)?;
        ensure!(matches!(resolve_response(reply)?, ServiceValue::Unit));
        ensure!(began.elapsed() >= OPERATION_TIMEOUT * 2);
        Ok(())
    }

    #[tokio::test]
    async fn actual_write_reports_sql_progress_through_its_settlement_worker() -> Result<()> {
        let store = MemoryStore::temporary().await?;
        let count = Arc::<RequestProgress>::default();
        let value = serde_json::json!(1);
        // Without a logical receipt this write needs no preflight SQL.
        // All database work happens on the retained worker.
        let result = REQUEST
            .scope(count.clone(), store.put("progress", &value))
            .await;
        store.close().await?;
        result?;
        ensure!(count.count() > 3, "worker did not report SQL results");
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn advancing_history_outlives_one_window_and_stalled_work_expires() -> Result<()> {
        crate::test_support::closing(async {
            let request = history_request();
            let (mut client, mut owner) = tokio::io::duplex(4096);
            let began = Instant::now();
            let sender = async {
                serve(&mut owner, &request.generation, request.id, None, async {
                    for _ in 0..4 {
                        tokio::time::sleep(OPERATION_TIMEOUT / 2).await;
                        advanced();
                    }
                    Ok(())
                }).await?;
                let reply = ServiceReply {
                    generation: request.generation.clone(),
                    id: request.id,
                    response: ServiceResponse::Success(Box::new(ServiceValue::Unit)),
                };
                write_frame(&mut owner, &reply, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT).await
            };
            let (sent, reply) = tokio::join!(sender, read_reply(&mut client, &request));
            sent?;
            ensure!(matches!(resolve_response(reply?)?, ServiceValue::Unit));
            ensure!(began.elapsed() >= OPERATION_TIMEOUT * 2);
            // One advance followed by a stall. Sampling the same value must
            // never send another progress frame or extend the silence window.
            let stuck = serve(&mut owner, &request.generation, request.id, None, async {
                advanced();
                std::future::pending::<Result<()>>().await
            });
            let result = tokio::select! {
                _ = stuck => anyhow::bail!("stalled dispatch completed"),
                result = tokio::time::timeout(OPERATION_TIMEOUT * 2, read_reply(&mut client, &request)) => result?,
            };
            ensure!(result.unwrap_err().to_string().contains("frame read deadline"));
            Ok(())
        }).await
    }

    #[tokio::test(start_paused = true)]
    async fn a_partial_progress_write_never_blocks_settlement_or_allows_a_final_frame() -> Result<()>
    {
        crate::test_support::closing(async {
            let request = history_request();
            for close_early in [false, true] {
                let (client, mut owner) = tokio::io::duplex(1);
                let (done, settled) = tokio::sync::oneshot::channel();
                let operation = serve(&mut owner, &request.generation, request.id, None, async {
                    advanced();
                    tokio::time::sleep(OPERATION_TIMEOUT / 2).await;
                    let _ = done.send(());
                    Ok(())
                });
                let reader = async {
                    let mut connection = Some(client);
                    if close_early {
                        connection.take();
                    }
                    tokio::time::timeout(OPERATION_TIMEOUT, settled).await??;
                    drop(connection);
                    Ok::<_, anyhow::Error>(())
                };
                let (result, observed) = tokio::join!(operation, reader);
                observed?;
                ensure!(result.unwrap_err().is::<OutcomeClientLeft>());
            }
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn progress_is_bound_to_the_request_and_strictly_increases() -> Result<()> {
        crate::test_support::closing(async {
            for case in [
                "wrong id",
                "changed generation",
                "repeated",
                "other operation",
            ] {
                let mut request = history_request();
                if case == "other operation" {
                    request.call = ServiceCall::RetireIfIdle;
                }
                let (mut client, mut owner) = tokio::io::duplex(4096);
                let frame = ServiceReply {
                    generation: if case == "changed generation" {
                        "older".into()
                    } else {
                        request.generation.clone()
                    },
                    id: if case == "wrong id" {
                        Uuid::new_v4()
                    } else {
                        request.id
                    },
                    response: ServiceResponse::OperationProgress(1),
                };
                for _ in 0..2 {
                    write_frame(&mut owner, &frame, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT)
                        .await?;
                }
                drop(owner);
                let error = read_reply(&mut client, &request)
                    .await
                    .unwrap_err()
                    .to_string();
                let expected = match case {
                    "wrong id" => "reply ID changed",
                    "changed generation" => "reply generation changed",
                    _ => "invalid memory operation progress",
                };
                ensure!(error.contains(expected), "{case}: {error}");
            }
            ensure!(resolve_response(ServiceResponse::OperationProgress(1)).is_err());
            Ok(())
        })
        .await
    }
}
