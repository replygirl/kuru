//! A2A 1.0 JSON-RPC events. Each subscription starts from a task snapshot.
//! Discard partial frames and artifact deltas on reconnect.
use super::{
    tasks::{Exchange, working},
    *,
};

// Charge framing and non-preview data per connection. Individual events
// and retained artifacts each stay within one result budget.
const MAX_WIRE: usize = MAX_BYTES * 32;

#[derive(Default)]
struct Frames {
    lines: http::EventLines,
    data: String,
    wire: usize,
}

impl Frames {
    fn push(&mut self, bytes: &[u8], mut accept: impl FnMut(Value) -> Result<()>) -> Result<()> {
        self.wire = self.wire.saturating_add(bytes.len());
        self.lines.push(bytes, |line| {
            if line.is_empty() {
                if !self.data.is_empty() {
                    let value: Value = serde_json::from_str(&self.data)
                        .map_err(|_| anyhow::anyhow!("invalid A2A event"))?;
                    let preview = working(&value["result"]["statusUpdate"]);
                    accept(value)?;
                    // A checked working update replaces the previous preview.
                    // No preview bytes are retained. Still charge SSE framing.
                    if preview {
                        self.wire -= self.data.len();
                    }
                    self.data.clear();
                }
            } else if let Some(value) = line.strip_prefix("data:") {
                let value = value.strip_prefix(' ').unwrap_or(value);
                ensure!(
                    self.data.len() + value.len() <= MAX_BYTES,
                    "A2A event too large"
                );
                self.data.push_str(value);
                self.data.push('\n');
            }
            Ok(())
        })
    }

    fn within_limit(&self, bound: bool) -> Result<bool> {
        ensure!(
            self.wire <= MAX_WIRE || bound,
            "A2A stream exceeds wire limit"
        );
        Ok(self.wire <= MAX_WIRE)
    }
}

#[derive(Default)]
struct Artifact {
    text: String,
    omitted: bool,
    closed: bool,
}

#[derive(Default)]
struct Artifacts {
    positions: BTreeMap<String, usize>,
    items: Vec<Artifact>,
    bytes: usize,
}

impl Artifacts {
    fn add(&mut self, artifact: &Value, append: bool, closed: bool) -> Result<()> {
        let id = artifact["artifactId"]
            .as_str()
            .filter(|id| !id.is_empty())
            .context("missing A2A artifact identity")?;
        self.bytes += serde_json::to_vec(artifact)?.len();
        ensure!(self.bytes <= MAX_BYTES, "A2A artifacts exceed size limit");
        let slot = if let Some(index) = self.positions.get(id) {
            &mut self.items[*index]
        } else {
            ensure!(!append, "A2A artifact missing its first chunk");
            self.positions.insert(id.to_owned(), self.items.len());
            self.items.push(Artifact::default());
            self.items.last_mut().context("missing A2A artifact")?
        };
        if !append {
            *slot = Artifact::default();
        } else {
            ensure!(!slot.closed, "A2A artifact appended after its last chunk");
        }
        let mut text = Vec::new();
        slot.omitted |= parts(artifact, &mut text);
        slot.text.push_str(&text.join("\n"));
        slot.closed = closed;
        Ok(())
    }

    fn finish(&mut self) -> Value {
        let mut parts = Vec::new();
        for item in self.items.drain(..) {
            if !item.text.is_empty() {
                parts.push(json!({"text":item.text}));
            }
            if item.omitted {
                parts.push(json!({"text":OMITTED}));
            }
        }
        json!([{"parts":parts}])
    }
}

#[derive(Default)]
struct Stream {
    started: bool,
    artifacts: Artifacts,
    answer: Option<Value>,
}

impl Stream {
    fn event(
        &mut self,
        result: Value,
        exchange: &mut Exchange<'_>,
        subscribing: bool,
    ) -> Result<()> {
        ensure!(self.answer.is_none(), "extra A2A event after settlement");
        let fields = ["message", "task", "statusUpdate", "artifactUpdate"];
        ensure!(
            fields
                .iter()
                .filter(|field| result.get(**field).is_some())
                .count()
                == 1,
            "invalid A2A stream result"
        );
        if !self.started {
            self.started = true;
            if result.get("message").is_some() && !subscribing {
                self.answer = Some(result);
                return Ok(());
            }
            let task = result
                .get("task")
                .context("A2A stream must start with its task")?;
            exchange.bind(task)?;
            if !working(task) {
                self.answer = Some(result);
            } else if let Some(artifacts) = task.get("artifacts") {
                for item in artifacts.as_array().context("invalid A2A artifacts")? {
                    self.artifacts.add(item, false, false)?;
                }
            }
        } else if let Some(update) = result.get("statusUpdate") {
            exchange.check_identity(update, true)?;
            ensure!(
                update["metadata"]["kuru"]["outputOmitted"] != true,
                "A2A output omitted"
            );
            if !working(update) {
                self.answer = Some(json!({"task":{
                    "status":update["status"],"artifacts":self.artifacts.finish()
                }}));
            }
        } else if let Some(update) = result.get("artifactUpdate") {
            exchange.check_identity(update, true)?;
            let flag = |name: &str| match update.get(name) {
                Some(value) => value.as_bool().context("invalid A2A artifact flag"),
                None => Ok(false),
            };
            self.artifacts
                .add(&update["artifact"], flag("append")?, flag("lastChunk")?)?;
        } else {
            bail!("unexpected A2A stream event");
        }
        Ok(())
    }
}

pub(super) async fn read(
    mut response: reqwest::Response,
    request: &Value,
    exchange: &mut Exchange<'_>,
) -> Result<Option<Value>> {
    if !http::event_stream(&response) {
        // A terminal subscription or refusal can precede SSE setup.
        let error = http::json(response)
            .await
            .map_err(|_| anyhow::anyhow!("A2A stream unavailable"))?;
        ensure!(error.get("error").is_some(), "expected A2A event stream");
        return exchange.result(error, request);
    }
    let mut frames = Frames::default();
    let mut stream = Stream::default();
    while let Ok(Some(chunk)) = response.chunk().await {
        frames.push(&chunk, |event| {
            if let Some(result) = exchange.result(event, request)? {
                stream.event(result, exchange, request["method"] == "SubscribeToTask")?;
            }
            Ok(())
        })?;
        if !frames.within_limit(exchange.is_bound())? {
            // As with a disconnect, recover only via the exact bound task.
            return Ok(None);
        }
        if stream.answer.is_some() {
            return Ok(stream.answer);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragmented_streams_split_multibyte_text_and_keep_protocol_limits() -> Result<()> {
        let mut frames = Frames::default();
        let mut values = Vec::new();
        for byte in
            ":ping\r\ndata:{\r\ndata:  \"text\":\"渡る\"}\r\n\r\ndata: {}\r\rdata: incomplete"
                .bytes()
        {
            frames.push(&[byte], |value| {
                values.push(value);
                Ok(())
            })?;
        }
        assert_eq!(values, [json!({"text":"渡る"}), json!({})]);
        let reject = |bytes: &[u8]| Frames::default().push(bytes, |_| Ok(())).is_err();
        assert!(reject(b"data:{\n\n"));
        assert!(reject(b"data:\xff\n"));
        assert!(reject(&vec![b'x'; MAX_BYTES + 16]));
        assert!(reject(
            format!("data: {}\n", "x".repeat(MAX_BYTES + 1)).as_bytes()
        ));
        frames.wire = MAX_WIRE;
        frames.push(b" ", |_| Ok(()))?;
        assert!(frames.within_limit(false).is_err());
        assert!(!frames.within_limit(true)?);
        Ok(())
    }
}
