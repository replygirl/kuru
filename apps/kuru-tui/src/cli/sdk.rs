//! Host one in-process conversation in an async Rust application.
//!
//! Call [dispatch_child] first in the executable, then use [Builder] to
//! inspect the workspace and start a [Session]. Await [Session::shutdown]
//! before leaving the Tokio runtime. Only this documented module and its
//! public event contract have the SDK compatibility promise.
use super::*;
use kuru_runtime::control::{
    Client, Host, Observation,
    review::{Decision, ReviewAuthority, ReviewEvent, Scope, ToolReview},
};
use serde_json::Value;
use tokio::task::JoinHandle;
use uuid::Uuid;

mod launch;
pub use launch::{Builder, Prepared};

/// Call before starting any threads, runtime, input or GUI. If this returns
/// a code, return it immediately from main. Ordinary startup gets None.
/// This is the complete alternative to [dispatch_memory] for new hosts.
pub fn dispatch_child() -> Result<Option<std::process::ExitCode>> {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    if let Some(code) = kuru_platform::unix::confinement::dispatch() {
        return Ok(Some(code));
    }
    let Some(entry) = memory_invocation() else {
        return Ok(None);
    };
    // Construct a runtime only in a reserved memory process. Keep its
    // synchronous entry and worker stack independent of the embedding.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 * 1024 * 1024)
        .build()?;
    runtime.block_on(runtime.spawn(Box::pin(memory_child(entry))))??;
    Ok(Some(std::process::ExitCode::SUCCESS))
}

enum MemoryInvocation {
    Supervisor,
    Service,
}

fn memory_invocation() -> Option<MemoryInvocation> {
    match std::env::args_os()
        .nth(1)
        .as_deref()
        .and_then(OsStr::to_str)
    {
        Some("--internal-dolt-supervisor") => Some(MemoryInvocation::Supervisor),
        Some("--internal-memory-service") => Some(MemoryInvocation::Service),
        _ => None,
    }
}

async fn memory_child(entry: MemoryInvocation) -> Result<()> {
    match entry {
        MemoryInvocation::Supervisor => kuru_memory::server::supervisor_entry().await,
        MemoryInvocation::Service => {
            // ArgsOs is thread-local. Hosts can run this future on Tokio workers.
            let arguments = std::env::args_os().skip(2).collect::<Vec<_>>();
            kuru_memory::service::service_entry(arguments).await
        }
    }
}

/// Handle only the two reserved memory child invocations. Existing hosts
/// using this function cannot launch restricted Linux shells.
/// Return from main immediately when this returns true. Never read stdin,
/// start a GUI or launch a second conversation before checking this.
pub async fn dispatch_memory() -> Result<bool> {
    let Some(entry) = memory_invocation() else {
        return Ok(false);
    };
    memory_child(entry).await?;
    Ok(true)
}

/// An offer from the live permission evaluator. Render the complete scope
/// and preview as untrusted text before returning a decision.
#[derive(Debug)]
#[non_exhaustive]
pub struct Permission {
    pub request: Uuid,
    pub turn: Uuid,
    pub label: String,
    pub scope: String,
    pub preview: String,
    pub whole_tool: bool,
    /// Untrusted explanation for an offer that cannot be remembered.
    pub remember_disabled_reason: Option<String>,
}

/// Only the offered action can be authorized. The host cannot mint grants.
#[derive(Clone, Copy, Debug)]
pub enum Answer {
    AllowOnce,
    Deny,
}

/// A bounded observation of the public session. Permission offers are
/// private to the host and never enter the public stream.
#[derive(Debug)]
#[non_exhaustive]
pub enum Event {
    /// The control stream's public seq, turn, kind and detail envelope.
    Update(Arc<Value>),
    /// A slow reader missed updates. Resume from this exact sequence.
    Resync {
        missed: u64,
        snapshot: Value,
    },
    Permission(Permission),
    /// A private supplemental workspace manifest. Display it in full as
    /// untrusted text before calling [Session::answer_instructions].
    Instructions {
        request: Uuid,
        turn: Uuid,
        manifest: String,
    },
    /// Withdraw either kind of private review with this request ID.
    PermissionClosed(Uuid),
}

struct Connection {
    client: Client,
    active: Option<Uuid>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(turn) = self.active {
            let _ = self.client.cancel(turn);
        }
        // Dropping the only client withdraws its questions and wakes the
        // driver. The driver still polls accepted work through settlement.
    }
}

/// One session with one host. Submit the next prompt after observing the
/// previous terminal outcome or its settled recovery snapshot.
#[must_use = "await shutdown before stopping the runtime"]
pub struct Session {
    id: String,
    connection: Connection,
    driver: Option<JoinHandle<Result<()>>>,
}

impl Session {
    /// Save this ID to resume in the same workspace later.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Submit an ordinary user prompt and return its opaque turn ID.
    pub fn submit(&mut self, prompt: impl Into<String>) -> Result<Uuid> {
        ensure!(self.driver.is_some(), "session stopped");
        ensure!(self.connection.active.is_none(), "a turn is already active");
        let (id, _) = self.connection.client.submit(prompt.into(), None)?;
        self.connection.active = Some(id);
        Ok(id)
    }

    /// Cancel just this turn. Keep reading until its terminal observation.
    pub fn cancel(&self, turn: Uuid) -> Result<bool> {
        self.connection.client.cancel(turn)
    }

    /// Answer a tool offer. Return false for a stale, repeated or unoffered answer.
    pub fn answer(&self, request: Uuid, answer: Answer) -> bool {
        self.connection.client.decide(
            request,
            match answer {
                Answer::AllowOnce => Decision::Once,
                Answer::Deny => Decision::Deny,
            },
        )
    }

    /// Trust this exact supplemental manifest once or reject it. Return
    /// false for a stale, repeated or unoffered answer, including tool IDs.
    pub fn answer_instructions(&self, request: Uuid, answer: Answer) -> bool {
        self.connection.client.decide(
            request,
            match answer {
                Answer::AllowOnce => Decision::TrustOnce,
                Answer::Deny => Decision::Reject,
            },
        )
    }

    /// Read the next public update or private permission offer. A terminal
    /// update carries completed, cancelled, denied or failed in detail.status.
    pub async fn next_event(&mut self) -> Result<Event> {
        let driver = self.driver.as_mut().context("session stopped")?;
        let observation = tokio::select! {
            next = self.connection.client.observe() => next.context("session stopped")?,
            result = driver => {
                self.driver = None;
                result??;
                bail!("session stopped");
            }
        };
        let event = match observation {
            Observation::Event(update) => {
                if update["kind"] == "terminal" {
                    self.connection.active = None;
                }
                Event::Update(update)
            }
            Observation::Gap { missed, snapshot } => {
                if snapshot["turn"].is_null() {
                    self.connection.active = None;
                }
                Event::Resync { missed, snapshot }
            }
            Observation::Review(ReviewEvent::Closed(id)) => Event::PermissionClosed(id),
            Observation::Review(ReviewEvent::Open(question)) => match question.scope {
                Scope::Tool {
                    label,
                    scope,
                    preview,
                    whole_tool,
                    remember_disabled_reason,
                } => Event::Permission(Permission {
                    request: question.request,
                    turn: question.turn,
                    label,
                    scope,
                    preview,
                    whole_tool,
                    remember_disabled_reason,
                }),
                Scope::Instructions { manifest } => Event::Instructions {
                    request: question.request,
                    turn: question.turn,
                    manifest,
                },
            },
            // This surface has one active turn and no submission queue.
            Observation::Disposition(_) => bail!("unexpected queued input"),
        };
        Ok(event)
    }

    /// Cancel unfinished work and wait for driver, tools and storage cleanup.
    pub async fn shutdown(self) -> Result<()> {
        drop(self.connection);
        if let Some(driver) = self.driver {
            driver.await??;
        }
        Ok(())
    }
}

async fn start(
    mut ready: Box<session::Ready>,
    lease: ProjectLease,
    data: Arc<Directory>,
    reviews: ReviewAuthority,
) -> Result<Session> {
    let setup = async {
        let (host, mut client) = Host::new(&ready.harness).await?;
        client.configure_reviews(reviews, 64 * 1024)?;
        Ok::<_, anyhow::Error>((host, client))
    }
    .await;
    let (host, client) = match setup {
        Ok(pair) => pair,
        Err(error) => return ready.cancel(error).await,
    };
    let id = host.session().to_owned();
    let driver = tokio::spawn(async move {
        let result = Box::pin(host.drive(&mut ready.harness)).await.map(|_| ());
        let result = finish(result, ready.harness.shutdown(false).await, "session");
        let result = finish(result, ready.memory.close().await, "memory");
        drop((lease, data));
        result
    });
    Ok(Session {
        id,
        connection: Connection {
            client,
            active: None,
        },
        driver: Some(driver),
    })
}
