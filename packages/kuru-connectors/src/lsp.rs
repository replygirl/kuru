//! A single owned stdio peer keeps one open document. The actor never sees
//! unchecked URIs or the peer's JSON-RPC envelope.

use std::{collections::BTreeSet, time::Duration};

use anyhow::{Context as _, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncBufRead, AsyncWrite};
use url::Url;

mod wire;

// Limit unrelated notifications while awaiting an answer. The protocol has no
// message that says a server has nothing to publish, so a quiet server ends the
// wait for a publication. That is an answer about evidence, not a failure.
const SIDE_MESSAGES: usize = 1024;
const PUBLICATION_IDLE: Duration = Duration::from_secs(3);
const PULL: &str = "textDocument/diagnostic";
// How often to repeat a request that the server itself cancelled.
const ATTEMPTS: usize = 8;

/// The server answered and refused this request. Its stream is still in step,
/// so the process stays usable.
#[derive(Debug)]
pub(crate) struct Rejected {
    repeat: bool,
}

impl Rejected {
    fn read(error: &Value) -> Self {
        let code = error["code"].as_i64();
        Self {
            // ContentModified, or ServerCancelled with leave to ask again.
            repeat: code == Some(-32801)
                || (code == Some(-32802) && error["data"]["retriggerRequest"] == true),
        }
    }
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("language server rejected the operation")
    }
}

impl std::error::Error for Rejected {}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Lookup {
    Diagnostics,
    Definition,
    References,
    Implementation,
    Hover,
    TypeDefinition,
    Symbols,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Position {
    pub(crate) line: u32,
    pub(crate) character: u32,
}

/// Servers can spell one file's URI differently, such as with an escaped
/// bracket or a lowercase drive letter. Compare the file that it names.
fn same_file(offered: &Value, open: &str) -> bool {
    let path = |uri: &str| {
        let url = Url::parse(uri).ok()?;
        let plain = url.scheme() == "file"
            && !url.has_host()
            && url.query().is_none()
            && url.fragment().is_none();
        plain.then(|| url.to_file_path().ok()).flatten()
    };
    offered.as_str().is_some_and(|offered| {
        offered == open || path(offered).is_some_and(|file| Some(file) == path(open))
    })
}

fn end(text: &str) -> Position {
    Position {
        line: text.bytes().filter(|byte| *byte == b'\n').count() as u32,
        character: text
            .rsplit_once('\n')
            .map_or(text, |(_, last)| last)
            .encode_utf16()
            .count() as u32,
    }
}

pub(crate) struct Query {
    pub(crate) root: String,
    pub(crate) language: String,
    pub(crate) uri: String,
    pub(crate) text: String,
    pub(crate) lookup: Lookup,
    pub(crate) position: Option<Position>,
}

/// What an answer says about the current text of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Evidence {
    Current,
    Unversioned,
    /// Nothing was published for this text. The rows are from earlier text.
    Earlier,
    /// Nothing was published for this file at all.
    Absent,
    /// The server still reports that it is loading the project.
    Loading,
}

impl Evidence {
    pub(crate) fn warning(self) -> Option<&'static str> {
        Some(match self {
            Self::Current => return None,
            Self::Unversioned => "Unversioned diagnostics may describe an earlier document.",
            Self::Earlier => {
                "The server published nothing for the current text. These diagnostics describe an earlier version."
            }
            Self::Absent => {
                "The server has published no diagnostics for this file. This does not show that the file is clean."
            }
            Self::Loading => {
                "The server is still loading the project, so this answer is incomplete. Ask again later."
            }
        })
    }
}

#[derive(Clone)]
pub(crate) struct Answer {
    pub(crate) value: Value,
    pub(crate) evidence: Evidence,
}

impl Answer {
    fn reply(value: Value) -> Self {
        Self {
            value,
            evidence: Evidence::Current,
        }
    }

    pub(crate) fn for_comparison(self) -> Result<Value> {
        match self.evidence {
            Evidence::Current => Ok(self.value),
            Evidence::Unversioned => bail!("server did not identify the diagnostic version"),
            Evidence::Earlier | Evidence::Absent => {
                bail!("server published no diagnostics for this version")
            }
            Evidence::Loading => bail!("server is still loading the project"),
        }
    }
}

struct Document {
    uri: String,
    version: i32,
    digest: [u8; 32],
    end: Position,
    diagnostics: Option<Answer>,
    /// The last publication before the text changed.
    earlier: Option<Value>,
}

#[derive(Default)]
pub(crate) struct Connection {
    reader: wire::Reader,
    initialized: bool,
    pull: bool,
    incremental: bool,
    version: i32,
    id: u64,
    document: Option<Document>,
    /// Work that the server announced and has not finished.
    work: BTreeSet<String>,
    /// The project was loaded once. Later work happens in the background.
    settled: bool,
}

impl Connection {
    fn loading(&self) -> bool {
        !self.settled && !self.work.is_empty()
    }

    fn progress(&mut self, params: &Value) -> Result<()> {
        let token = &params["token"];
        ensure!(
            token.is_string() || token.is_number(),
            "invalid progress token"
        );
        let token = token.to_string();
        match params["value"]["kind"].as_str() {
            Some("begin") => {
                ensure!(
                    token.len() <= 256 && self.work.len() < SIDE_MESSAGES,
                    "excess language server work"
                );
                self.work.insert(token);
            }
            Some("end") => {
                self.work.remove(&token);
            }
            _ => {}
        }
        Ok(())
    }
}

fn is_empty(value: &Value) -> bool {
    value.is_null() || value.as_array().is_some_and(Vec::is_empty)
}

pub(crate) struct Peer<'a> {
    pub(crate) state: &'a mut Connection,
    pub(crate) input: &'a mut (dyn AsyncWrite + Unpin + Send),
    pub(crate) output: &'a mut (dyn AsyncBufRead + Unpin + Send),
    pub(crate) idle: Duration,
}

impl Peer<'_> {
    /// Any byte from the server restarts the wait. The caller limits how many
    /// frames, and this limits how much data, one answer can take.
    async fn pending_frame(&mut self, idle: Duration, initial: u64) -> Result<Value> {
        ensure!(
            self.state.reader.received - initial <= 4 * crate::MAX_BYTES as u64,
            "excess language server traffic"
        );
        self.state.reader.read(&mut self.output, Some(idle)).await
    }

    /// The next frame, or None once the server is quiet between two frames.
    async fn frame_or_quiet(&mut self, initial: u64) -> Result<Option<Value>> {
        match self.pending_frame(PUBLICATION_IDLE, initial).await {
            Err(error) if error.is::<tokio::time::error::Elapsed>() => {
                if self.state.reader.partial() {
                    return self.pending_frame(self.idle, initial).await.map(Some);
                }
                Ok(None)
            }
            frame => frame.map(Some),
        }
    }

    /// Wait while the server reports loading. False means that it went quiet
    /// with work still open, so its answers remain incomplete.
    async fn finish_loading(&mut self) -> Result<bool> {
        let initial = self.state.reader.received;
        let mut side_messages = 0;
        while self.state.loading() {
            let message = match self.pending_frame(self.idle, initial).await {
                Err(error)
                    if error.is::<tokio::time::error::Elapsed>()
                        && !self.state.reader.partial() =>
                {
                    return Ok(false);
                }
                message => message?,
            };
            // Loading a large project reports far more steps than this.
            if message["method"] != "$/progress" {
                side_messages += 1;
                ensure!(
                    side_messages < SIDE_MESSAGES,
                    "excess language server traffic"
                );
            }
            self.observe(message).await?;
        }
        Ok(true)
    }

    /// An empty answer from a server that has only just started can mean that
    /// it has not looked yet. Give it the chance to announce that it is loading.
    async fn starts_loading(&mut self) -> Result<bool> {
        let initial = self.state.reader.received;
        for _ in 0..SIDE_MESSAGES {
            if self.state.loading() {
                return Ok(true);
            }
            match self.frame_or_quiet(initial).await? {
                Some(message) => self.observe(message).await?,
                None => break,
            }
        }
        self.state.settled = true;
        Ok(false)
    }

    /// Ask until the answer has content or the project is known to be loaded.
    async fn settled_answer(&mut self, method: &str, params: &Value) -> Result<Answer> {
        for _ in 0..SIDE_MESSAGES {
            let mut value = self.ask(method, params).await?;
            if method == PULL {
                ensure!(
                    value["kind"] == "full" && value["items"].is_array(),
                    "missing language diagnostics"
                );
                value = value["items"].take();
            }
            if !is_empty(&value) {
                let evidence = if self.state.loading() {
                    Evidence::Loading
                } else {
                    self.state.settled = true;
                    Evidence::Current
                };
                return Ok(Answer { value, evidence });
            }
            if self.state.settled || (!self.state.loading() && !self.starts_loading().await?) {
                return Ok(Answer::reply(value));
            }
            if !self.finish_loading().await? {
                return Ok(Answer {
                    value,
                    evidence: Evidence::Loading,
                });
            }
        }
        bail!("excess language server traffic")
    }

    async fn published(&mut self) -> Result<Answer> {
        let initial = self.state.reader.received;
        for _ in 0..SIDE_MESSAGES {
            let document = self.state.document.as_ref().context("no open document")?;
            if let Some(answer) = &document.diagnostics {
                let mut answer = answer.clone();
                if is_empty(&answer.value) && self.state.loading() {
                    if self.finish_loading().await? {
                        continue;
                    }
                    answer.evidence = Evidence::Loading;
                }
                return Ok(answer);
            }
            let earlier = document.earlier.clone();
            if self.state.loading() && !self.finish_loading().await? {
                return Ok(Answer {
                    value: earlier.unwrap_or_else(|| json!([])),
                    evidence: Evidence::Loading,
                });
            }
            if self.has_publication() {
                continue;
            }
            let Some(message) = self.frame_or_quiet(initial).await? else {
                return Ok(match earlier {
                    Some(value) => Answer {
                        value,
                        evidence: Evidence::Earlier,
                    },
                    None => Answer {
                        value: json!([]),
                        evidence: Evidence::Absent,
                    },
                });
            };
            self.observe(message).await?;
        }
        bail!("excess language server traffic")
    }

    fn has_publication(&self) -> bool {
        self.state
            .document
            .as_ref()
            .is_some_and(|document| document.diagnostics.is_some())
    }

    async fn send(&mut self, message: Value) -> Result<()> {
        wire::send(&mut self.input, message, self.idle).await
    }

    async fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        self.send(json!({"jsonrpc":"2.0","method":method,"params":params}))
            .await
    }

    async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.state.id += 1;
        let id = self.state.id;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await?;
        let initial = self.state.reader.received;
        for _ in 0..SIDE_MESSAGES {
            let mut message = self.pending_frame(self.idle, initial).await?;
            if message.get("method").is_some() {
                self.observe(message).await?;
                continue;
            }
            ensure!(message["id"] == id, "unexpected language response");
            if let Some(error) = message.get("error") {
                return Err(Rejected::read(error).into());
            }
            return Ok(message
                .get_mut("result")
                .context("missing language result")?
                .take());
        }
        bail!("excess language server traffic")
    }

    /// A server can cancel its own work when the project changes under it.
    async fn ask(&mut self, method: &str, params: &Value) -> Result<Value> {
        let mut attempt = 1;
        loop {
            match self.request(method, params.clone()).await {
                Err(error)
                    if attempt < ATTEMPTS
                        && error
                            .downcast_ref::<Rejected>()
                            .is_some_and(|rejected| rejected.repeat) =>
                {
                    attempt += 1;
                }
                result => return result,
            }
        }
    }

    // Server requests convey no workspace authority. A null response to
    // configuration items supplies no settings or client environment.
    pub(crate) async fn observe(&mut self, mut message: Value) -> Result<()> {
        let method = message["method"]
            .as_str()
            .context("unexpected language response")?;
        if let Some(id) = message.get("id") {
            ensure!(
                id.is_string() || id.is_number(),
                "invalid server request id"
            );
            let reply = match method {
                "workspace/configuration" => {
                    let items = message["params"]["items"]
                        .as_array()
                        .context("invalid configuration request")?;
                    ensure!(items.len() <= 128, "too many requested language settings");
                    json!({"jsonrpc":"2.0","id":id,"result":vec![Value::Null;items.len()]})
                }
                "window/workDoneProgress/create" => {
                    json!({"jsonrpc":"2.0","id":id,"result":null})
                }
                "workspace/applyEdit" => {
                    json!({"jsonrpc":"2.0","id":id,"result":{"applied":false}})
                }
                _ => {
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unsupported request"}})
                }
            };
            return self.send(reply).await;
        }
        if method == "$/progress" {
            return self.state.progress(&message["params"]);
        }
        if method == "textDocument/publishDiagnostics"
            && let Some(doc) = self.state.document.as_mut()
        {
            let params = &mut message["params"];
            if same_file(&params["uri"], &doc.uri)
                && (params["version"].is_null() || params["version"] == doc.version)
                && params["diagnostics"].is_array()
            {
                // A publication without a version can belong to a previous
                // snapshot of the same URI. Never displace stronger evidence.
                let evidence = if params["version"].is_null() {
                    Evidence::Unversioned
                } else {
                    Evidence::Current
                };
                let stronger = doc
                    .diagnostics
                    .as_ref()
                    .is_some_and(|known| known.evidence == Evidence::Current);
                if evidence == Evidence::Current || !stronger {
                    doc.diagnostics = Some(Answer {
                        value: params["diagnostics"].take(),
                        evidence,
                    });
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn read_idle(&mut self) -> Result<Value> {
        self.state.reader.read(&mut self.output, None).await
    }

    async fn initialize(&mut self, root: &str) -> Result<()> {
        let result = self
            .request(
                "initialize",
                json!({
                    "processId":std::process::id(),
                    "rootUri":root,
                    "workspaceFolders":[{"uri":root,"name":"project"}],
                    "capabilities":{
                        "general":{"positionEncodings":["utf-16"]},
                        "workspace":{"configuration":true,"workspaceFolders":true},
                        "window":{"workDoneProgress":true},
                        "textDocument":{
                            "documentSymbol":{"hierarchicalDocumentSymbolSupport":true},
                            "publishDiagnostics":{"versionSupport":true},
                            "diagnostic":{"dynamicRegistration":false},
                            "hover":{"contentFormat":["plaintext"]}
                        }
                    }
                }),
            )
            .await
            // Without a handshake there is no session to keep.
            .map_err(|error| match error.is::<Rejected>() {
                true => anyhow::anyhow!("language server refused to start"),
                false => error,
            })?;
        let caps = &result["capabilities"];
        ensure!(caps.is_object(), "missing language capabilities");
        ensure!(
            caps["positionEncoding"].is_null() || caps["positionEncoding"] == "utf-16",
            "unsupported language position encoding"
        );
        let sync = &caps["textDocumentSync"];
        self.state.incremental = *sync == 2 || sync["change"] == 2;
        self.state.pull = caps["diagnosticProvider"].is_object();
        self.notify("initialized", json!({})).await?;
        self.state.initialized = true;
        Ok(())
    }

    async fn close_document(&mut self) -> Result<()> {
        if let Some(doc) = self.state.document.take() {
            self.notify(
                "textDocument/didClose",
                json!({"textDocument":{"uri":doc.uri}}),
            )
            .await?;
        }
        Ok(())
    }

    async fn sync(&mut self, query: &Query) -> Result<()> {
        if !self.state.initialized {
            self.initialize(&query.root).await?;
        }
        let digest: [u8; 32] = Sha256::digest(query.text.as_bytes()).into();
        if let Some(doc) = &self.state.document {
            if doc.uri != query.uri {
                self.close_document().await?;
            } else if doc.digest == digest {
                return Ok(());
            }
        }
        let version = self
            .state
            .version
            .checked_add(1)
            .context("language document version limit")?;
        self.state.version = version;
        if let Some(doc) = &self.state.document {
            let mut change = json!({"text":query.text});
            if self.state.incremental {
                change["range"] = json!({"start":{"line":0,"character":0},"end":doc.end});
            }
            self.notify(
                "textDocument/didChange",
                json!({
                    "textDocument":{"uri":query.uri,"version":version},"contentChanges":[change]
                }),
            )
            .await?;
        } else {
            self.notify(
                "textDocument/didOpen",
                json!({"textDocument":{
                    "uri":query.uri,"languageId":query.language,"version":version,"text":query.text
                }}),
            )
            .await?;
        }
        // A different file was closed above, so this is the same one.
        let earlier = self
            .state
            .document
            .take()
            .and_then(|doc| doc.diagnostics.map(|known| known.value).or(doc.earlier));
        self.state.document = Some(Document {
            uri: query.uri.clone(),
            version,
            digest,
            end: end(&query.text),
            diagnostics: None,
            earlier,
        });
        Ok(())
    }

    pub(crate) async fn query(&mut self, query: Query) -> Result<Answer> {
        self.sync(&query).await?;
        let mut params = json!({"textDocument":{"uri":query.uri}});
        let method = match query.lookup {
            Lookup::Diagnostics if self.state.pull => PULL,
            Lookup::Diagnostics => return self.published().await,
            Lookup::Definition => "textDocument/definition",
            Lookup::References => {
                params["context"] = json!({"includeDeclaration":true});
                "textDocument/references"
            }
            Lookup::Implementation => "textDocument/implementation",
            Lookup::Hover => "textDocument/hover",
            Lookup::TypeDefinition => "textDocument/typeDefinition",
            Lookup::Symbols => "textDocument/documentSymbol",
        };
        if method != PULL
            && let Some(position) = query.position
        {
            params["position"] = json!(position);
        }
        self.settled_answer(method, &params).await
    }

    pub(crate) async fn shutdown(&mut self) -> Result<()> {
        self.close_document().await?;
        self.request("shutdown", Value::Null).await?;
        self.send(json!({"jsonrpc":"2.0","method":"exit"})).await
    }
}

#[cfg(test)]
mod tests;
