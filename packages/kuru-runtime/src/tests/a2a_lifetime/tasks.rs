use super::*;

fn request(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","id":"probe","method":method,"params":params})
}

pub(super) async fn call(app: &axum::Router, method: &str, params: Value) -> Value {
    let (status, reply) = timeout(
        TURN_SETTLEMENT,
        rpc(app.clone(), request(method, params), BEARER, "1.0"),
    )
    .await
    .expect("A2A task operation stalled");
    assert_eq!(status, 200);
    assert_eq!(reply["id"], "probe");
    reply
}

fn immediate(id: &str) -> Value {
    let mut body = message(id);
    body["params"]["configuration"] = json!({"returnImmediately":true,"historyLength":0});
    body
}

#[tokio::test]
async fn a2a_task_cancel_reaches_the_running_provider_and_observes_settlement() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = Arc::new(TurnProvider {
            hold_first: true,
            ..Default::default()
        });
        let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        let (_, admitted) = timeout(
            turn_admission_deadline(),
            rpc(app.clone(), immediate("hold"), BEARER, "1.0"),
        )
        .await?;
        let task = &admitted["result"]["task"];
        assert_eq!(task["status"]["state"], "TASK_STATE_WORKING", "{admitted}");
        assert!(task.get("history").is_none());
        let id = &task["id"];
        timeout(turn_admission_deadline(), provider.started.notified()).await?;
        assert!(shared.try_lock().is_err());
        for method in ["GetTask", "ListTasks", "CancelTask"] {
            let (status, _) = rpc(
                app.clone(),
                request(method, json!({"id":id})),
                "wrong",
                "1.0",
            )
            .await;
            assert_eq!(status, 401);
        }
        let current = call(&app, "GetTask", json!({"id":id})).await;
        assert_eq!(current["result"]["history"][0]["parts"][0]["text"], "hold");
        let listed = call(&app, "ListTasks", json!({"status":"TASK_STATE_WORKING"})).await;
        assert_eq!(listed["result"]["tasks"][0]["id"], *id);
        assert_eq!(listed["result"]["totalSize"], 1);
        for method in ["GetTask", "CancelTask"] {
            let unknown = call(&app, method, json!({"id":"foreign"})).await;
            assert_eq!(unknown["error"]["code"], -32001);
        }
        assert_eq!(provider.dropped.load(Ordering::SeqCst), 0);
        let stop = call(&app, "CancelTask", json!({"id":id})).await;
        assert_eq!(
            stop["result"]["status"]["state"], "TASK_STATE_CANCELED",
            "{stop}"
        );
        assert!(stop.to_string().contains("may have been delivered"));
        assert_eq!(provider.dropped.load(Ordering::SeqCst), 1);
        let again = call(&app, "CancelTask", json!({"id":id})).await;
        assert_eq!(again["error"]["code"], -32002);
        let (_, retried) = rpc(app.clone(), immediate("hold"), BEARER, "1.0").await;
        assert!(retried.get("error").is_some());
        assert_eq!(provider.speaking.load(Ordering::SeqCst), 1);
        let (_, fresh) = rpc(app.clone(), message("fresh"), BEARER, "1.0").await;
        assert!(fresh["result"]["message"].is_object(), "{fresh}");
        assert_eq!(provider.speaking.load(Ordering::SeqCst), 2);
        let stopped = call(&app, "GetTask", json!({"id":id})).await;
        assert_eq!(stopped["result"], stop["result"]);
        let mut harness = shared.lock().await;
        harness.shutdown(false).await?;
        harness.memory.clone().close().await
    })
    .await
}

async fn revise_journals(harness: &Harness, mut revise: impl FnMut(&mut Value)) -> Result<()> {
    let prefix = format!("{}/session/{}/turn/", harness.scope, harness.session.id);
    let cut = harness.memory.begin_state_read_cut().await?;
    let page = cut.page(&prefix, None).await?;
    cut.close().await?;
    assert!(!page.values.is_empty() && page.next.is_none());
    let updates: Vec<_> = page
        .values
        .into_iter()
        .map(|(key, mut row)| {
            revise(&mut row.value);
            (key, row.value)
        })
        .collect();
    harness.memory.put_many(&updates).await
}

#[tokio::test]
async fn a2a_task_list_handles_ties_filters_history_and_a_local_lookalike() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::engine::ingress::{AgentMessage, AgentRole, session_id, tasks::TaskStore};
        let provider = Fake::new(|request| {
            if request.instructions.contains("Phase: deliberate") {
                answer("PRIVATE_DELIBERATION")
            } else {
                answer("a public answer")
            }
        });
        let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        for id in ["first", "second"] {
            let (_, reply) = rpc(app.clone(), message(id), BEARER, "1.0").await;
            assert!(reply["result"]["message"].is_object(), "{reply}");
        }
        let fake_id = {
            let mut h = shared.lock().await;
            revise_journals(&h, |row| {
                row["ingress"]["updated_ns"] = json!(1_000_000_000u64)
            })
            .await?;
            let id = session_id("local");
            h.memory
                .create_session(&id, Mode::Freudian, "private")
                .await?;
            h.resume_session(&id).await?;
            h.run_controlled("PRIVATE_LOCAL", None, "first", &CancellationToken::new())
                .await?;
            TaskStore::new(&h).id(&AgentMessage {
                context: "local".into(),
                id: "first".into(),
                role: AgentRole::User,
                target: None,
                prompt: "PRIVATE_LOCAL".into(),
                admitted: None,
            })
        };
        let calls = provider.requests.lock().unwrap().len();
        let hidden = call(&app, "GetTask", json!({"id":fake_id})).await;
        assert_eq!(hidden["error"]["code"], -32001);
        let all = call(&app, "ListTasks", json!({})).await;
        assert_eq!(all["result"]["totalSize"], 2, "{all}");
        assert_eq!(all["result"]["pageSize"], 50);
        assert_eq!(all["result"]["nextPageToken"], "");
        assert!(all["result"]["tasks"][0].get("artifacts").is_none());
        assert!(all["result"]["tasks"][0].get("history").is_none());
        let mut params = json!({
            "pageSize":1,"contextId":"lifetime","status":"TASK_STATE_COMPLETED",
            "statusTimestampAfter":"1970-01-01T00:00:01Z","historyLength":2,"includeArtifacts":true
        });
        let first = call(&app, "ListTasks", params.clone()).await;
        let selected = &first["result"]["tasks"][0];
        assert_eq!(selected["artifacts"], json!([]));
        assert_eq!(
            selected["history"][1]["parts"][0]["text"],
            "a public answer"
        );
        assert!(!first.to_string().contains("PRIVATE"));
        params["pageToken"] = first["result"]["nextPageToken"].clone();
        let next = call(&app, "ListTasks", params.clone()).await;
        assert_eq!(next["result"]["nextPageToken"], "");
        assert_eq!(next["result"]["totalSize"], 2);
        let second = &next["result"]["tasks"][0];
        assert!(selected["id"].as_str() < second["id"].as_str());
        assert_eq!(
            selected["status"]["timestamp"],
            second["status"]["timestamp"]
        );
        params["contextId"] = json!("different");
        let foreign = call(&app, "ListTasks", params).await;
        assert_eq!(foreign["error"]["code"], -32602);
        for filter in [
            json!({"contextId":"local"}),
            json!({"status":"TASK_STATE_CANCELED"}),
            json!({"statusTimestampAfter":"1970-01-01T00:00:01.000000001Z"}),
        ] {
            let empty = call(&app, "ListTasks", filter).await;
            assert_eq!(empty["result"]["totalSize"], 0, "{empty}");
        }
        for invalid in [
            json!({"pageSize":0}),
            json!({"pageSize":101}),
            json!({"pageToken":"123"}),
            json!({"status":"COMPLETED"}),
            json!({"statusTimestampAfter":"yesterday"}),
            json!({"historyLength":-1}),
            json!({"contextId":" "}),
            json!({"includeArtifacts":"yes"}),
        ] {
            let bad = call(&app, "ListTasks", invalid).await;
            assert_eq!(bad["error"]["code"], -32602);
        }
        let id = &selected["id"];
        let one = call(&app, "GetTask", json!({"id":id,"historyLength":1})).await;
        assert_eq!(one["result"]["history"].as_array().unwrap().len(), 1);
        assert_eq!(one["result"]["history"][0]["role"], "ROLE_AGENT");
        let cancel = call(&app, "CancelTask", json!({"id":id})).await;
        assert_eq!(cancel["error"]["code"], -32002);
        let mut attached = message("extra");
        attached["params"]["message"]["taskId"] = id.clone();
        let (_, reply) = rpc(app.clone(), attached, BEARER, "1.0").await;
        assert_eq!(reply["error"]["code"], -32004);
        let (_, reused) = rpc(app.clone(), immediate("first"), BEARER, "1.0").await;
        assert_eq!(
            reused["result"]["task"]["status"]["state"],
            "TASK_STATE_COMPLETED"
        );
        assert_eq!(provider.requests.lock().unwrap().len(), calls);
        let mut h = shared.lock().await;
        h.shutdown(false).await?;
        h.memory.clone().close().await
    })
    .await
}

pub(super) async fn lose_binding_reply(
    shared: &tokio::sync::Mutex<Harness>,
    app: &axum::Router,
) -> Result<()> {
    let (mut committed, release) = shared.lock().await.pause_after_next_memory_write();
    drop(release);
    let failed = rpc(app.clone(), message("binding"), BEARER, "1.0").await.1;
    assert_eq!(failed["error"]["code"], -32603);
    committed.try_recv()?;
    assert!(!shared.lock().await.is_agent_conversation());
    Ok(())
}

#[tokio::test]
async fn a2a_retry_reconciles_the_committed_conversation_binding() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = Fake::new(|_| answer("recovered binding"));
        let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        lose_binding_reply(&shared, &app).await?;
        assert!(provider.requests.lock().unwrap().is_empty());
        let retry = rpc(app, message("binding"), BEARER, "1.0").await.1;
        let mut harness = shared.lock().await;
        harness.shutdown(false).await?;
        harness.memory.clone().close().await?;
        assert_eq!(
            retry["result"]["message"]["contextId"], "lifetime",
            "{retry}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a2a_restart_settles_only_the_matching_pending_public_turn_without_replay() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::engine::ingress::{AgentMessage, AgentRole, tasks::TaskStore};
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let (config, options) = restart_options(project.path(), data.path()).await?;
        let provider = Arc::new(TurnProvider {
            hold_first: true,
            ..Default::default()
        });
        let mut prior = Harness::new(
            config.clone(),
            project.path(),
            MemoryStore::open(options.clone()).await?,
            provider.clone(),
            None,
        )
        .await?;
        let message_id = "abandoned";
        let incoming = AgentMessage {
            context: "lifetime".into(),
            id: message_id.into(),
            role: AgentRole::User,
            target: None,
            prompt: message_id.into(),
            admitted: None,
        };
        let store = TaskStore::new(&prior);
        let id = store.id(&incoming);
        // Drop the driver future during real provider work, then close the
        // old harness before its in-memory abort marker can be consumed.
        let cancellation = CancellationToken::new();
        let turn = prior.run_agent(&incoming, &cancellation, &store);
        tokio::select! {
            started = timeout(turn_admission_deadline(), provider.started.notified()) => started?,
            result = turn => anyhow::bail!("provider ended early: {result:?}"),
        }
        let session = prior.session.id.clone();
        revise_journals(&prior, |row| {
            assert_eq!(row["possible_dispatch"], true);
            assert_eq!(row["interruption_marker"], false);
            row["ingress"]["context"] = json!("foreign");
        })
        .await?;
        prior.shutdown(false).await?;
        prior.memory.clone().close().await?;
        drop(store);
        drop(prior);

        let memory = MemoryStore::open(options).await?;
        let harness = Harness::new(
            config,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        let denied = rpc(app.clone(), message("next"), BEARER, "1.0").await.1;
        assert_eq!(denied["error"]["code"], -32603);
        let pending = memory
            .public_transcript_page(&session, None, 1)
            .await?
            .pending
            .unwrap();
        assert_eq!(pending.turn_id, message_id);
        {
            let harness = shared.lock().await;
            revise_journals(&harness, |row| {
                row["ingress"]["context"] = json!("lifetime")
            })
            .await?;
        }
        let fresh = rpc(app.clone(), message("next"), BEARER, "1.0").await.1;
        let old = call(&app, "GetTask", json!({"id":id})).await;
        let retry = rpc(app, message(message_id), BEARER, "1.0").await.1;
        let page = memory.public_transcript_page(&session, None, 2).await?;
        shared.lock().await.shutdown(false).await?;
        memory.close().await?;
        assert_eq!(
            fresh["result"]["message"]["contextId"], "lifetime",
            "{fresh}"
        );
        assert!(page.pending.is_none());
        let kuru_memory::PublicTranscriptEntry::Turn { record } = &page.records[1] else {
            anyhow::bail!("interrupted turn disappeared");
        };
        assert_eq!(record.node_id, pending.node_id);
        assert_eq!(
            record.settlement,
            kuru_memory::PublicTurnSettlement::Interrupted
        );
        assert_eq!(old["result"]["status"]["state"], "TASK_STATE_FAILED");
        assert!(old.to_string().contains("may have been delivered"));
        assert_eq!(
            retry["error"]["message"],
            "turn may have reached external work"
        );
        assert_eq!(provider.speaking.load(Ordering::SeqCst), 2);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a2a_task_unresolved_dispatch_is_explicit_and_cannot_restart_itself() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = Arc::new(TurnProvider {
            fail_first: true,
            ..Default::default()
        });
        let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        let (_, failed) = rpc(app.clone(), message("unconfirmed"), BEARER, "1.0").await;
        assert_eq!(failed["error"]["code"], -32603);
        let before = call(&app, "ListTasks", json!({"historyLength":2})).await;
        assert!(!before.to_string().contains("PRIVATE"));
        let prior = &before["result"]["tasks"][0];
        assert_eq!(prior["status"]["state"], "TASK_STATE_FAILED", "{before}");
        {
            let h = shared.lock().await;
            revise_journals(&h, |row| {
                assert_eq!(row["possible_dispatch"], true);
                assert_eq!(
                    row["transitions"].as_array_mut().unwrap().pop(),
                    Some(json!("interrupted"))
                );
                row["interruption_marker"] = json!(false);
                row["ingress"].as_object_mut().unwrap().remove("stop");
            })
            .await?;
        }
        drop(app);
        let restarted = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        let inspected = call(&restarted, "GetTask", json!({"id":prior["id"]})).await;
        assert_eq!(inspected["result"]["status"]["state"], "TASK_STATE_FAILED");
        let description = inspected.to_string();
        assert!(
            description.contains("unresolved") && description.contains("may have been delivered"),
            "{description}"
        );
        assert!(!description.contains("PRIVATE"));
        let (_, replay) = rpc(restarted, message("unconfirmed"), BEARER, "1.0").await;
        assert_eq!(replay["error"]["code"], -32603);
        assert_eq!(provider.speaking.load(Ordering::SeqCst), 1);
        let mut h = shared.lock().await;
        h.shutdown(false).await?;
        h.memory.clone().close().await
    })
    .await
}
