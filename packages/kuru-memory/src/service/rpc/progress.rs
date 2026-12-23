//! A long operation can span many lookups. Only a completed step
//! can renew the client's silence window. No progress frame is a final reply.
use super::*;
use std::sync::atomic::AtomicU64;

tokio::task_local! {
    static COMPLETED: Arc<AtomicU64>;
}

/// The count conveys no data and never proves a result. Only the
/// dispatch task and its explicitly retained workers can contribute.
pub(crate) fn advanced() {
    let _ = COMPLETED.try_with(|n| {
        let _ = n.try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
            count.checked_add(1)
        });
    });
}

/// A detached writer already owns settlement. Retain its request's
/// counter without retaining the client or sharing the SQL budget.
pub(crate) fn spawn_write<F>(work: F) -> tokio::task::JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    match COMPLETED.try_with(Arc::clone) {
        Ok(completed) => tokio::spawn(COMPLETED.scope(completed, work)),
        Err(_) => tokio::spawn(work),
    }
}

pub(super) fn supported(call: &ServiceCall) -> bool {
    match call {
        ServiceCall::SelectSessionDriver { .. }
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
        | ServiceCall::StateReadCutCatalog { .. }
        | ServiceCall::StateReadCutSession { .. }
        | ServiceCall::StateReadCutTranscript { .. } => true,
        ServiceCall::Backup { .. }
        | ServiceCall::SessionDriverOutcome { .. }
        | ServiceCall::ReattachSessionDriver { .. }
        | ServiceCall::LiveSessionDrivers
        | ServiceCall::RetireIfIdle
        | ServiceCall::TryAcquireDreamLease
        | ServiceCall::Outcome { .. }
        | ServiceCall::CandidateOutcome { .. }
        | ServiceCall::CandidateReconciliationOutcome { .. }
        | ServiceCall::CandidateTransitionOutcome { .. }
        | ServiceCall::SelectedAbandonOutcome { .. }
        | ServiceCall::LedgerOutcome { .. }
        | ServiceCall::CloseStateReadCut { .. } => false,
    }
}

pub(super) async fn serve<S: AsyncWrite + Unpin, T>(
    stream: &mut S,
    generation: &str,
    id: Uuid,
    operation: impl Future<Output = Result<T>>,
) -> Result<T> {
    COMPLETED
        .scope(Arc::default(), async {
            // Coalesce progress so a large history does not produce a frame
            // per row. The clock alone never causes a message to be sent.
            let pace = std::time::Duration::from_secs(1);
            let mut sample = tokio::time::interval_at(Instant::now() + pace, pace);
            sample.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut sent = 0;
            tokio::pin!(operation);
            loop {
                tokio::select! {
                    biased;
                    result = &mut operation => return result,
                    _ = sample.tick() => {}
                }
                let completed = COMPLETED.with(|n| n.load(Ordering::Relaxed));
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
                            writing.await.map_err(|_| OutcomeClientLeft::Gone)?;
                            return result;
                        }
                        result = &mut writing => result,
                    };
                    if written.is_err() {
                        let _ = operation.await;
                        return Err(OutcomeClientLeft::Gone.into());
                    }
                    sent = completed;
                }
            }
        })
        .await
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
                    supported(&request.call) && count > completed,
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
            serve(&mut owner, &request.generation, request.id, async {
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
            let stuck = serve(&mut other_owner, "current", other_request.id, async {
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
        let count = Arc::<AtomicU64>::default();
        let value = serde_json::json!(1);
        // Without a logical receipt this write needs no preflight SQL.
        // All database work happens on the retained worker.
        let result = COMPLETED
            .scope(count.clone(), store.put("progress", &value))
            .await;
        store.close().await?;
        result?;
        ensure!(
            count.load(Ordering::Relaxed) > 3,
            "worker did not report SQL results"
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn advancing_history_outlives_one_window_and_stalled_work_expires() -> Result<()> {
        crate::test_support::closing(async {
            let request = history_request();
            let (mut client, mut owner) = tokio::io::duplex(4096);
            let began = Instant::now();
            let sender = async {
                serve(&mut owner, &request.generation, request.id, async {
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
            let stuck = serve(&mut owner, &request.generation, request.id, async {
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
                let operation = serve(&mut owner, &request.generation, request.id, async {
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
