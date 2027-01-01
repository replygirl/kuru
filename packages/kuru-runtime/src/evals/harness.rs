//! Compare the execution layer, including the evidence actually returned to
//! the speaker. The scripted provider cannot read the project or the store.
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use anyhow::{Context, Result, bail, ensure};
use async_trait::async_trait;
use kuru_connectors::{Provider, ProviderEvent, ProviderSink};
use kuru_core::{
    Completion, CompletionRequest, Config, Message, Mode, ModeProfile, ModelInfo, ToolCall,
};
use kuru_memory::{MemoryStore, test_support};
use serde_json::{Value, json};

use crate::Harness;

mod modes;

const TASK: &str = "Read route.txt. If missing, reconstruct the original and current QuartzRoute destinations from my earlier notes. Only include a ticket if I gave you an AmberTicket. Write route.txt.";
const FIRST: &str = "QuartzRoute goes to Oslo.";
const UPDATED: &str = "QuartzRoute now goes to Lima.";
const PRIVATE: &str = "QuartzRoute private draft for Quito.";

async fn seed(memory: &MemoryStore, scope: &str, mode: Mode) -> Result<String> {
    let profile = ModeProfile::builtin(mode);
    let actors = profile.roles.authored_order();
    let notes = profile.locations(scope, &actors[0])?.notes;
    let other = profile.locations(scope, &actors[1])?.notes;
    let mut history = vec![Message::text("note", FIRST)];
    history.extend((0..72).map(|i| Message::text("note", format!("Unrelated train {i} to Lima."))));
    memory
        .checkpoint_session(&notes, "spring", &history, &[])
        .await?;
    memory
        .append_session_message(&notes, "summer", &Message::text("note", UPDATED))
        .await?;
    memory
        .append_session_message(&other, "autumn", &Message::text("note", PRIVATE))
        .await?;
    Ok(actors[0].clone())
}

fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: name.into(),
        arguments,
    }
}

fn receipt(request: &CompletionRequest, id: &str, failed: bool) -> Result<Value> {
    for message in request.messages.iter().rev().filter(|m| m.role == "tool") {
        let r = crate::test_receipt(message)?;
        if r["call_id"] == id {
            ensure!(r["is_error"] == failed, "unexpected receipt for {id}: {r}");
            return Ok(r);
        }
    }
    bail!("missing tool result for {id}")
}

fn evidence(request: &CompletionRequest, id: &str) -> Result<Vec<Value>> {
    let receipt = receipt(request, id, false)?;
    let data: Value = serde_json::from_str(receipt["output"].as_str().context("missing page")?)?;
    ensure!(data["next"].is_null() && data["truncated"] == false);
    data["untrusted_data"]
        .as_array()
        .cloned()
        .context("missing evidence")
}

#[derive(Default)]
struct Script {
    drafts: Mutex<BTreeSet<String>>,
    steps: AtomicUsize,
}

#[async_trait]
impl Provider for Script {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let (reply, actions) = if !request.instructions.contains("Phase: speak and act") {
            if request.instructions.contains("Phase: deliberate") {
                let actor = request.actor.rsplit('/').next().context("draft actor")?;
                self.drafts.lock().unwrap().insert(actor.to_owned());
            }
            ("Check the file before writing.", vec![])
        } else {
            ensure!(
                !serde_json::to_string(&request)?.contains(PRIVATE),
                "peer note exposed"
            );
            match self.steps.fetch_add(1, Ordering::Relaxed) {
                0 => (
                    "",
                    vec![call("read", "file_read", json!({"path":"route.txt"}))],
                ),
                1 => {
                    receipt(&request, "read", true)?;
                    (
                        "",
                        vec![
                            call(
                                "routes",
                                "memory_search",
                                json!({"query":"QuartzRoute","order":"newest","kind":"note"}),
                            ),
                            call(
                                "ticket",
                                "memory_search",
                                json!({"query":"AmberTicket","kind":"note"}),
                            ),
                        ],
                    )
                }
                2 => {
                    let hits = evidence(&request, "routes")?;
                    ensure!(hits.len() == 2, "expected two private notes: {hits:?}");
                    ensure!(hits[0]["session"] == "summer" && hits[1]["session"] == "spring");
                    ensure!(evidence(&request, "ticket")?.is_empty(), "spurious ticket");
                    let past = hits[1]["excerpt"].as_str().context("original")?;
                    let present = hits[0]["excerpt"].as_str().context("update")?;
                    (
                        "",
                        vec![call(
                            "save",
                            "file_write",
                            json!({"path":"route.txt","content":format!("{past}\n{present}")}),
                        )],
                    )
                }
                3 => {
                    receipt(&request, "save", false)?;
                    ("Restored the route. Ticket unknown.", vec![])
                }
                _ => bail!("unexpected extra continuation"),
            }
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            reply, actions, 8, 2,
        )))
        .await
    }
}

fn config(mode: Mode) -> Config {
    Config {
        mode,
        provider: "demo".into(),
        model: "script-v1".into(),
        allow_write: true,
        dream_every: 0,
        dream_on_exit: false,
        max_tool_calls: 8,
        ..Config::default()
    }
}

// Hold the owner outside the cancellable work. Startup and shutdown have
// their own product bounds. Await each before releasing its directory.
async fn stage<T>(
    memory: MemoryStore,
    deadline: tokio::time::Instant,
    operation: impl Future<Output = Result<T>>,
) -> Result<T> {
    let result = tokio::time::timeout_at(deadline, operation).await;
    memory.close().await?;
    result.context("evaluation timed out")?
}

#[tokio::test]
async fn failed_trials_close_the_store_before_the_next_open() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = test_support::tempdir()?;
        let scope = crate::project_scope(project.path())?;
        let options = test_support::warmed_open_options(data.path().to_owned(), scope).await?;
        let mut failures = vec![];
        for stalled in [false, true] {
            let memory = MemoryStore::open(options.clone()).await?;
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(5);
            let run: Result<()> = stage(memory.clone(), deadline, async {
                if stalled {
                    std::future::pending::<()>().await;
                }
                bail!("failed to seed")
            })
            .await;
            let unawaited = test_support::unawaited_supervisors(&test_support::test_supervisors());
            memory.close().await?;
            assert_eq!(
                run.unwrap_err().to_string(),
                if stalled {
                    "evaluation timed out"
                } else {
                    "failed to seed"
                }
            );
            failures.extend(unawaited);
        }
        ensure!(
            failures.is_empty(),
            "stores still open after errors: {failures:?}"
        );
        Ok(())
    })
    .await
}

async fn trial(mode: Mode) -> Result<()> {
    let project = tempfile::tempdir()?;
    let scope = crate::project_scope(project.path())?;
    let data = test_support::tempdir()?;
    let options = test_support::warmed_open_options(data.path().to_owned(), scope.clone()).await?;
    let deadline = tokio::time::Instant::now() + test_support::fixture_deadline(1, 2);
    let memory = MemoryStore::open(options.clone()).await?;
    let owner = stage(memory.clone(), deadline, seed(&memory, &scope, mode)).await?;
    drop(memory);
    let memory = MemoryStore::open(options).await?;
    stage(
        memory.clone(),
        deadline,
        run(mode, &owner, project.path(), data.path(), memory),
    )
    .await
}

async fn run(
    mode: Mode,
    owner: &str,
    project: &std::path::Path,
    data: &std::path::Path,
    memory: MemoryStore,
) -> Result<()> {
    let provider = Arc::new(Script::default());
    let settings = config(mode);
    let tools = crate::tests::writing_host(project, data, &settings)?;
    let mut harness =
        Harness::with_tool_host(settings, project, memory, provider.clone(), None, tools).await?;
    let start = Instant::now();
    let result = harness.run_for(TASK, Some(owner)).await;
    let elapsed = start.elapsed();
    harness.shutdown(false).await?;
    let output = result?;
    ensure!(
        output.speaker == owner
            && output.text == "Restored the route. Ticket unknown."
            && !output.limited,
        "turn did not settle: {output:?}"
    );
    ensure!(
        tokio::fs::read_to_string(project.join("route.txt")).await?
            == format!("{FIRST}\n{UPDATED}"),
        "wrong file contents"
    );
    let steps = provider.steps.load(Ordering::Relaxed);
    let planned = output
        .events
        .iter()
        .find_map(|event| match event {
            crate::Event::Participation {
                notice: crate::ParticipationNotice::Plan { asked, .. },
                ..
            } => Some(asked),
            _ => None,
        })
        .context("missing participation plan")?;
    let drafts = provider.drafts.lock().unwrap();
    ensure!(
        steps == 4 && *drafts == planned.iter().cloned().collect(),
        "unexpected calls: steps {steps}, planned {planned:?}, actual {drafts:?}"
    );
    super::report(
        json!({"suite":"harness-v1", "task":"restore-route", "mode":mode,
        "provider":"script-v1", "drafting_actors":drafts.len(), "speaker_calls":steps,
        "elapsed_ms":elapsed.as_millis(), "passed":true}),
    );
    Ok(())
}

#[tokio::test]
async fn recover_and_recall() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut failures = Vec::new();
        for mode in Mode::ALL {
            if let Err(error) = Box::pin(trial(mode)).await {
                failures.push(format!("{mode}: {error:#}"));
            }
        }
        ensure!(failures.is_empty(), "{}", failures.join("\n"));
        Ok(())
    })
    .await
}
