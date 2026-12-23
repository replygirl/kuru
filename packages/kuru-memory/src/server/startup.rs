//! The lifetime channel is also the opener's only evidence of bootstrap work.
//! Counters advance on completed steps, never on retries or elapsed time.

use super::*;
use crate::progress::OpenTicks;
use tokio::sync::watch;

impl Request {
    pub(super) fn transport_window(&self) -> Duration {
        Duration::from_millis(self.timeout_millis) + SUPERVISOR_TRANSPORT_ALLOWANCE
    }

    pub(super) async fn send(
        &self,
        channel: &mut (impl AsyncWrite + Unpin),
        spawned: Instant,
    ) -> Result<()> {
        timeout(self.transport_window(), write_frame(channel, self))
            .await
            .map_err(|elapsed| readiness_deadline(elapsed.into(), ReadinessPart::Write, spawned))?
            .context("send memory supervisor startup request")
    }

    pub(super) async fn readiness(
        &self,
        output: &mut (impl AsyncRead + Unpin),
        spawned: Instant,
        ticks: Option<&OpenTicks>,
    ) -> Result<(Endpoint, bool)> {
        let mut observed = 0;
        loop {
            // Only an entire, validated frame from the private channel can
            // advance this open. A partial or replayed frame proves nothing.
            let response = timeout(self.transport_window(), read_frame(output))
                .await
                .map_err(|elapsed| {
                    readiness_deadline(elapsed.into(), ReadinessPart::Read, spawned)
                })?
                .context("read memory supervisor readiness response")?;
            match response {
                Response::Progress(count) => {
                    ensure!(
                        self.observe_progress && count > observed,
                        "invalid memory supervisor progress"
                    );
                    observed = count;
                    if let Some(ticks) = ticks {
                        ticks.advance();
                    }
                }
                Response::Ready { endpoint, owned } => {
                    crate::progress::milestone(ticks, crate::open_timeline::Event::SupervisorReady);
                    ensure!(
                        owned || self.read_only,
                        "writable memory requires an owned supervisor lifetime"
                    );
                    return Ok((endpoint, owned));
                }
                Response::Failed(message) => bail!("memory server startup failed: {message}"),
                Response::TemplateRejected(message) => {
                    return Err(TemplateVerdict::new(format!(
                        "memory server startup rejected the store template: {message}"
                    ))
                    .into());
                }
            }
        }
    }
}

/// One owned start, including any proved port-collision retries.
pub(super) struct Startup<W> {
    output: W,
    window: Duration,
    pub(super) deadline: Instant,
    count: Option<u64>,
}

impl<W: AsyncWrite + Unpin> Startup<W> {
    pub(super) fn new(output: W, window: Duration, observed: bool) -> Self {
        Self {
            output,
            window,
            deadline: Instant::now() + window,
            count: observed.then_some(0),
        }
    }

    pub(super) async fn advanced(&mut self) -> Result<()> {
        self.deadline = Instant::now() + self.window;
        if let Some(count) = &mut self.count {
            *count += 1;
            timeout_at(
                self.deadline,
                write_frame(&mut self.output, &Response::Progress(*count)),
            )
            .await
            .context("memory supervisor progress channel stalled")??;
        }
        Ok(())
    }

    pub(super) async fn ready(&mut self, endpoint: Endpoint, owned: bool) -> Result<()> {
        timeout(
            self.window,
            write_frame(&mut self.output, &Response::Ready { endpoint, owned }),
        )
        .await
        .context("memory supervisor readiness channel stalled")?
    }

    /// Each change of phase follows a completed operation on the proved
    /// directory. A watch coalesces steps that finish in one poll.
    pub(super) async fn bootstrap(
        &mut self,
        mut completed: watch::Receiver<()>,
        operation: impl Future<Output = Result<()>>,
    ) -> Result<()> {
        tokio::pin!(operation);
        loop {
            // Poll the step and any progress it produced before the timer.
            // A step may complete and start the next in a single poll.
            if let Some(result) = timeout_at(self.deadline, async {
                tokio::select! {
                    biased;
                    result = &mut operation => Some(result),
                    Ok(()) = completed.changed() => None,
                }
            })
            .await?
            {
                return result;
            }
            self.advanced().await?;
        }
    }
}

/// Keep diagnostics in the supervisor. Only completion is observed outside.
pub(super) struct BootstrapPhase {
    pub(super) name: &'static str,
    completed: watch::Sender<()>,
}

impl BootstrapPhase {
    pub(super) fn new() -> (Self, watch::Receiver<()>) {
        let (completed, observations) = watch::channel(());
        (
            Self {
                name: "checking the bootstrap data directory",
                completed,
            },
            observations,
        )
    }

    pub(super) fn next(&mut self, name: &'static str) {
        self.name = name;
        self.advanced();
    }

    pub(super) fn advanced(&self) {
        self.completed.send_replace(());
    }
}
