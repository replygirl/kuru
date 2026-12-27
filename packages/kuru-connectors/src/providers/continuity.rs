//! Responses' optional historical input. The live tool handshake takes
//! precedence and keeps a plain input to fall back to on item refusal.
use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod record;
mod replay;
pub(super) use replay::Wire;

#[cfg(test)]
mod tests;

type Binding = [u8; 32];

/// A private per-invocation exchange with the owning actor. Deliberately
/// absent from CompletionRequest, provider events and content blocks.
pub struct Continuity {
    session: String,
    turn: String,
    invocation: String,
    channel: Option<(String, String)>,
    rows: Vec<Row>,
    private_len: usize,
    route: Option<Binding>,
    settled: Option<record::Record>,
    omitted: u64,
    refused: bool,
}

struct Row {
    from_end: usize,
    stored: Option<Previous>,
}

struct Previous {
    turn: String,
    invocation: String,
    material: String,
    summaries: Vec<String>,
}

impl std::fmt::Debug for Continuity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Continuity").finish_non_exhaustive()
    }
}

impl Continuity {
    pub fn new(session: String, turn: String, invocation: String) -> Self {
        Self {
            session,
            turn,
            invocation,
            channel: None,
            rows: vec![],
            private_len: 0,
            route: None,
            settled: None,
            omitted: 0,
            refused: false,
        }
    }

    /// The owning actor may use a distinct request channel to avoid
    /// disturbing a live tool call. Bind the mapping to that exact channel.
    pub fn separate_channel(&mut self, actor: &str, channel: String) {
        self.channel = Some((actor.to_owned(), channel));
    }

    /// Only the projected, uncompacted private suffix is eligible. Positions
    /// are one-based from the end, so dropping older messages can't shift them.
    pub fn clear_history(&mut self) {
        self.rows.clear();
    }

    pub fn push(&mut self, from_end: usize, prior: Option<(String, String, String, Vec<String>)>) {
        let stored = prior.map(|(turn, invocation, material, summaries)| Previous {
            turn,
            invocation,
            material,
            summaries,
        });
        self.rows.push(Row { from_end, stored });
    }

    pub fn admit(&mut self, private_len: usize) {
        self.private_len = private_len;
    }

    pub fn omitted(&self) -> u64 {
        self.omitted
    }

    pub fn refused(&self) -> bool {
        self.refused
    }

    /// A redacted or truncated assistant no longer matches. Never persist a
    /// second copy of it to work around that intentional change.
    pub fn material(&mut self, message: &Message) -> Option<String> {
        self.settled.take()?.encode(message)
    }

    pub(super) fn capture(
        &mut self,
        request: &CompletionRequest,
        response: &Value,
        completion: &Completion,
    ) {
        self.settled = self.route.and_then(|route| {
            let owner = self.owner(request, route, &self.turn, &self.invocation)?;
            record::Record::capture(owner, response, completion)
        });
    }

    fn owner(
        &self,
        request: &CompletionRequest,
        route: Binding,
        turn: &str,
        invocation: &str,
    ) -> Option<Binding> {
        let actor = match &self.channel {
            Some((actor, channel)) if channel == &request.actor => actor,
            Some(_) => return None,
            None => &request.actor,
        };
        self.binding(route, actor, &request.model, turn, invocation)
    }

    fn binding(
        &self,
        route: Binding,
        actor: &str,
        model: &str,
        turn: &str,
        invocation: &str,
    ) -> Option<Binding> {
        digest(&(
            "kuru-responses-v1",
            route,
            actor,
            model,
            &self.session,
            turn,
            invocation,
        ))
    }

    pub(super) fn refusal(&mut self, selected: usize) {
        // The one plain retry drops every optional group sent on the first attempt.
        self.omitted += selected as u64;
        self.refused = true;
    }

    pub(super) fn live_binding(&self, request: &CompletionRequest) -> Option<Binding> {
        self.binding(self.route?, &request.actor, &request.model, &self.turn, "")
    }

    pub(super) fn matches_recipient(
        &self,
        provider: &ResponsesProvider,
        key: Option<&str>,
    ) -> bool {
        self.route.is_some() && self.route == provider.recipient(key)
    }
}

fn digest(value: &impl Serialize) -> Option<Binding> {
    // Stream existing material directly into the hash. Never allocate a
    // second serialized copy of a large item or a recipient's credentials.
    struct Fingerprint(Sha256);
    impl std::io::Write for Fingerprint {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.update(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut hash = Fingerprint(Sha256::new());
    serde_json::to_writer(&mut hash, value).ok()?;
    Some(hash.0.finalize().into())
}

impl ResponsesProvider {
    pub(super) fn recipient(&self, key: Option<&str>) -> Option<Binding> {
        // The same login can rotate its bearer. A different login, key or
        // exact endpoint must never inherit this context. Keep the legacy
        // binding for built-ins, but isolate named providers even when
        // they share both an endpoint and a key.
        if let Some(alias) = &self.alias {
            return digest(&("kuru-named-responses-v1", alias, &self.base, key));
        }
        digest(&(
            &self.base,
            self.is_subscription(),
            self.login_binding(),
            key,
        ))
    }
}

/// Position in the original plain input for a continuing live tool call.
/// The same admitted historical group must still be present on the next hop.
pub(super) type Anchors = BTreeMap<Binding, Range<usize>>;

#[derive(Debug)]
pub(super) struct Refused;
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("provider refused encrypted reasoning")
    }
}
impl std::error::Error for Refused {}
