//! Cross the real Responses transport, per-part visibility and managed Dolt
//! boundaries in the same test. The mock issuer has no access to actor state.
use super::*;
use axum::{
    Json, Router,
    extract::State,
    http::header::CONTENT_TYPE,
    routing::{get, post},
};
use kuru_connectors::ResponsesProvider;
use kuru_core::{ContextSource, VisibilityPolicy};

const PREFIX: &str = "OPAQUE-NATIVE-ITEM-";

struct Visible {
    base: Arc<dyn VisibilityPolicy>,
    hidden: Arc<AtomicBool>,
}

impl VisibilityPolicy for Visible {
    fn context_sources(&self, identity: &str, phase: ActorPhase) -> Vec<ContextSource> {
        let mut sources = self.base.context_sources(identity, phase);
        if self.hidden.load(Ordering::Acquire) {
            sources.retain(|source| !matches!(source, ContextSource::OwnHistory(_)));
        }
        sources
    }

    fn allows_delivery(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool {
        self.base.allows_delivery(sender, recipient, active)
    }
}

struct Script {
    hidden: Arc<AtomicBool>,
    blank_draft: AtomicBool,
    consult: AtomicBool,
    read: AtomicBool,
    peer: String,
    requests: Mutex<Vec<Value>>,
}

impl Script {
    fn len(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    fn since(&self, start: usize) -> Vec<Value> {
        self.requests.lock().unwrap()[start..].to_vec()
    }
}

fn positions(request: &Value) -> Vec<usize> {
    request["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| {
            item["encrypted_content"]
                .as_str()?
                .strip_prefix(PREFIX)?
                .parse()
                .ok()
        })
        .collect()
}

async fn respond(
    State(script): State<Arc<Script>>,
    Json(request): Json<Value>,
) -> impl axum::response::IntoResponse {
    let prompt = request["instructions"].as_str().unwrap();
    let blank = prompt.contains(prompts::DELIBERATE) && script.blank_draft.load(Ordering::Acquire);
    let mut output = vec![];
    if prompt.contains(prompts::SPEAK) && script.consult.swap(false, Ordering::SeqCst) {
        output.push(
            json!({"type":"function_call","name":"peer_send","call_id":"ask-peer",
            "arguments":json!({"to":script.peer,"message":"Can you check?"}).to_string()}),
        );
    } else if prompt.contains(prompts::SPEAK) && script.read.swap(false, Ordering::SeqCst) {
        output.push(
            json!({"type":"function_call","name":"file_read","call_id":"read-proof",
            "arguments":json!({"path":"evidence.txt"}).to_string()}),
        );
    } else {
        let text = if prompt.contains(prompts::CONSULT) {
            "peer advice"
        } else if prompt.contains(prompts::DELIBERATE) {
            if blank {
                "ordinary draft after blank summary"
            } else {
                "draft"
            }
        } else if prompt == crate::context_compaction::COMPACTION_INSTRUCTION {
            "retained summary"
        } else {
            "final reply"
        };
        output.push(json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":text}]}));
    }
    let ordinal = {
        let mut list = script.requests.lock().unwrap();
        list.push(request);
        list.len()
    };
    if !script.hidden.load(Ordering::Acquire) {
        let summary = if blank {
            json!([{"type":"summary_text","text":" "}])
        } else {
            json!([])
        };
        output.insert(
            0,
            json!({"type":"reasoning","id":format!("rs-hidden-{ordinal}"),
            "encrypted_content":format!("{PREFIX}{ordinal}"),"summary":summary}),
        );
    }
    let response = json!({"type":"response.completed","response":{
        "id":format!("received-{ordinal}"),"status":"completed","output":output,
        "usage":{"input_tokens":18,"output_tokens":8}
    }});
    (
        [(CONTENT_TYPE, "text/event-stream")],
        format!("data: {response}\n\n"),
    )
}

#[tokio::test]
async fn granted_history_restores_deliberation_and_consultation_through_retry_and_compaction()
-> Result<()> {
    kuru_memory::test_support::closing(Box::pin(history())).await
}

async fn history() -> Result<()> {
    let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
    let ids = profile.roles.authored_order();
    let (a, b) = (&ids[0], &ids[1]);
    let hidden = Arc::new(AtomicBool::new(false));
    profile.visibility = Arc::new(Visible {
        base: profile.visibility.clone(),
        hidden: hidden.clone(),
    });
    let script = Arc::new(Script {
        hidden: hidden.clone(),
        blank_draft: AtomicBool::new(false),
        consult: AtomicBool::new(true),
        read: AtomicBool::new(true),
        peer: b.clone(),
        requests: Mutex::new(vec![]),
    });
    let app = Router::new()
        .route(
            "/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
        )
        .route("/responses", post(respond))
        .with_state(script.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let provider = Arc::new(ResponsesProvider::new(
        &format!("http://{}", listener.local_addr()?),
        "",
    )?);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let project = tempfile::tempdir()?;
    tokio::fs::write(project.path().join("evidence.txt"), "authorised read proof").await?;
    let memory = MemoryStore::temporary().await?;
    let config = Config {
        provider: "responses".into(),
        model: "fixture".into(),
        mode: Mode::Ifs,
        max_rounds: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    };
    let mut harness = Harness::new_with_test_profile(
        config,
        project.path(),
        memory.clone(),
        provider,
        None,
        profile,
    )
    .await?;
    let token = CancellationToken::new();
    let first = Box::pin(harness.run_for("ask", Some(a))).await?;
    ensure!(first.text == "final reply" && first.speaker == *a);
    ensure!(!serde_json::to_string(&first)?.contains(PREFIX));
    let initial = script.since(0);
    let find = |phase: &str| {
        initial
            .iter()
            .position(|request| request["instructions"].as_str().unwrap().contains(phase))
            .map(|index| index + 1)
            .with_context(|| format!("missing {phase}"))
    };
    let consulted = find(prompts::CONSULT)?;
    let draft = find(prompts::DELIBERATE)?;
    let speaking = find(prompts::SPEAK)?;
    ensure!(positions(&initial[speaking - 1]).contains(&draft));
    ensure!(positions(&initial[consulted - 1]).is_empty());
    let reading =
        initial
            .iter()
            .position(|request| {
                request["input"].as_array().unwrap().iter().any(|item| {
                    item["type"] == "function_call_output" && item["call_id"] == "ask-peer"
                })
            })
            .context("missing live peer receipt")?
            + 1;
    ensure!(
        initial.last().unwrap()["input"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["type"] == "function_call_output" && item["call_id"] == "read-proof")
    );

    let boundary = script.len();
    let TurnAdmission::Run { key, journal, .. } = harness
        .admit_turn("recover", Some(b), "safe", TurnOrigin::Local, &token)
        .await?
    else {
        bail!("expected a new safe turn")
    };
    harness.record_interruption(&key, journal, None).await?;
    let recovered = Box::pin(harness.retry_last(&token)).await?;
    ensure!(!recovered.reused);
    let requests = script.since(boundary);
    ensure!(
        positions(&requests[0]).contains(&consulted),
        "consultation {consulted} absent from recovered history {:?}, advice present {}, draft {draft}, speaking {speaking}",
        requests.iter().map(positions).collect::<Vec<_>>(),
        requests[0]["input"].to_string().contains("peer advice")
    );
    ensure!(requests.iter().all(|r| !positions(r).contains(&draft)));
    let before = script.len();
    ensure!(Box::pin(harness.retry_last(&token)).await?.reused);
    ensure!(before == script.len());

    let originals = memory
        .begin_active_export()
        .await?
        .provenance()
        .excluded_native_continuations;
    hidden.store(true, Ordering::Release);
    Box::pin(harness.run_for("private history held", Some(a))).await?;
    let withheld = script.since(before);
    ensure!(!withheld.is_empty() && withheld.iter().all(|request| positions(request).is_empty()));
    ensure!(
        memory
            .begin_active_export()
            .await?
            .provenance()
            .excluded_native_continuations
            == originals
    );

    hidden.store(false, Ordering::Release);
    let before = script.len();
    Box::pin(harness.run_for("allowed again", Some(a))).await?;
    let granted = script.since(before);
    let previous = positions(&granted[0]);
    // This unrestricted route keeps the author's sent wording. It must
    // never inherit the recipient's private consultation items.
    ensure!(
        previous.contains(&draft)
            && previous.contains(&reading)
            && previous.contains(&initial.len())
            && previous.contains(&speaking)
            && !previous.contains(&consulted),
        "restored positions {previous:?} from draft={draft} mail={speaking} peer={consulted} read={reading}"
    );
    ensure!(granted[0].to_string().contains("Can you check?"));
    ensure!(granted[0]["input"].as_array().unwrap().iter().any(|item| {
        item["type"] == "function_call_output"
            && item["call_id"] == "read-proof"
            && item["output"]
                .as_str()
                .is_some_and(|text| text.contains("authorised read proof"))
    }));

    let before = script.len();
    let stored = memory
        .begin_active_export()
        .await?
        .provenance()
        .excluded_native_continuations;
    let notices = Box::pin(harness.compact_controlled(Some(a), &token)).await?;
    ensure!(notices.len() == 1 && notices[0].starts_with("Compacted"));
    ensure!(
        script
            .since(before)
            .iter()
            .all(|request| positions(request).is_empty())
    );
    ensure!(
        memory
            .begin_active_export()
            .await?
            .provenance()
            .excluded_native_continuations
            == stored
    );
    let before = script.len();
    script.blank_draft.store(true, Ordering::Release);
    Box::pin(harness.run_for("after compaction", Some(a))).await?;
    let compacted = script.since(before);
    let spoken = compacted
        .iter()
        .find(|r| r["instructions"].as_str().unwrap().contains(prompts::SPEAK))
        .context("missing reply after blank draft summary")?;
    ensure!(
        spoken["input"]
            .to_string()
            .contains("ordinary draft after blank summary")
    );
    ensure!(positions(spoken).is_empty());
    ensure!(
        positions(&compacted[0]).is_empty(),
        "summarised reasoning returned"
    );
    ensure!(
        compacted[0].to_string().contains("retained summary"),
        "rolling summary absent"
    );
    let archive = harness
        .actor_memory(&harness.memory, a, ActorPhase::Speak)
        .await?
        .native_after(0, 64)
        .await?;
    ensure!(
        archive
            .records
            .iter()
            .filter_map(|row| row.completion.as_ref())
            .any(|saved| saved.material.contains(&format!("{PREFIX}{draft}")))
    );
    ensure!(!serde_json::to_string(&harness.history().await?)?.contains(PREFIX));

    let before = script.len();
    let TurnAdmission::Run {
        key, mut journal, ..
    } = harness
        .admit_turn("uncertain", Some(a), "unsafe", TurnOrigin::Local, &token)
        .await?
    else {
        bail!("expected a new turn")
    };
    harness
        .mark_possible_dispatch(&key, &mut journal, &token)
        .await?;
    harness.record_interruption(&key, journal, None).await?;
    let refusal = Box::pin(harness.retry_last(&token))
        .await
        .err()
        .context("unexpected dispatch")?;
    ensure!(refusal.is::<TurnPreviouslyDispatched>() && before == script.len());
    harness.shutdown(false).await?;
    server.abort();
    memory.close().await
}
