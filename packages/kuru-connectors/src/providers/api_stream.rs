//! Bounded HTTP SSE delivery for configured text and tool protocols. A
//! provider decides which deltas count as progress and when a reply settles.
use std::time::Duration;

use super::{
    ProviderEvent, ProviderFailureKind, ProviderSink,
    diagnostics::{self, Operation},
};
use crate::{MAX_BYTES, ProviderSilence, http};
use anyhow::{Result, ensure};

const MAX_WIRE: usize = 32 * MAX_BYTES;

#[derive(Default)]
pub(super) struct Flow {
    pub retained: usize,
    pub done: bool,
    pub failure: Option<ProviderFailureKind>,
    pub observations: Vec<ProviderEvent>,
}

pub(super) trait Decode: Send {
    const OPERATION: Operation;
    fn flow(&mut self) -> &mut Flow;
    fn event(&mut self, data: &str) -> Result<()>;
}

fn line<D: Decode>(decoder: &mut D, data: &mut String, line: &str) -> Result<()> {
    if let Some(field) = line.strip_prefix("data:") {
        let value = field.strip_prefix(' ').unwrap_or(field);
        ensure!(
            !decoder.flow().done && data.len() + value.len() < MAX_BYTES,
            diagnostics::stream_protocol(D::OPERATION)
        );
        if !data.is_empty() {
            data.push('\n');
        }
        data.push_str(value);
    } else if line.is_empty() && !data.is_empty() {
        decoder.event(data)?;
        data.clear();
    } else if line
        .strip_prefix("event:")
        .is_some_and(|v| v.trim() == "error")
    {
        return Err(diagnostics::stream_failed(D::OPERATION));
    }
    Ok(())
}

pub(super) async fn drive<D: Decode>(
    mut response: reqwest::Response,
    sink: &mut dyn ProviderSink,
    idle: Duration,
    decoder: &mut D,
) -> Result<()> {
    let operation = D::OPERATION;
    ensure!(
        http::event_stream(&response),
        "{operation} response is not an event stream"
    );
    ensure!(
        response.content_length().unwrap_or(0) <= MAX_WIRE as u64,
        "{operation} stream exceeds wire size limit"
    );
    let mut lines = http::EventLines::default();
    let mut data = String::new();
    let mut wire = 0usize;
    let mut deadline = tokio::time::Instant::now() + idle;
    loop {
        let chunk = tokio::time::timeout_at(deadline, response.chunk())
            .await
            .map_err(|_| ProviderSilence(format!("{operation} stream exceeded idle timeout")))?
            .map_err(|error| diagnostics::transport(operation, error))?;
        let Some(chunk) = chunk else {
            sink.emit(ProviderEvent::Failed {
                kind: ProviderFailureKind::Incomplete,
            })
            .await?;
            anyhow::bail!(diagnostics::StreamCutOff(match operation {
                Operation::ChatCompletion => "Chat stream closed before [DONE]",
                _ => "Messages stream closed before completion",
            }));
        };
        wire = wire.saturating_add(chunk.len());
        ensure!(
            wire <= MAX_WIRE,
            "{operation} stream exceeds wire size limit"
        );
        for bytes in chunk.chunks(8192) {
            let previous = decoder.flow().retained;
            let result = lines.push(bytes, |text| line(decoder, &mut data, text));
            let flow = decoder.flow();
            if flow.retained > previous {
                sink.request_progress(Duration::ZERO);
            }
            for event in flow.observations.drain(..) {
                sink.emit(event).await?;
            }
            if result.is_err()
                && let Some(kind) = flow.failure
            {
                sink.emit(ProviderEvent::Failed { kind }).await?;
            }
            result?;
            if flow.done {
                return Ok(());
            }
        }
        deadline = tokio::time::Instant::now() + idle;
    }
}
