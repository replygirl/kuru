//! A subscription owns its ID and its acknowledged list filter. Never
//! retain notice bodies or give a listener an operation's other capabilities.
use serde_json::{Value, json};

use super::Era;
use crate::mcp::Changes;

pub(crate) const ID: &str = "io.modelcontextprotocol/subscriptionId";
const ACK: &str = "notifications/subscriptions/acknowledged";
const LISTS: [(&str, &str, &str); 3] = [
    (
        "tools",
        "toolsListChanged",
        "notifications/tools/list_changed",
    ),
    (
        "resources",
        "resourcesListChanged",
        "notifications/resources/list_changed",
    ),
    (
        "prompts",
        "promptsListChanged",
        "notifications/prompts/list_changed",
    ),
];

#[derive(Clone, Copy)]
pub(crate) struct Filter([bool; 3]);

impl Filter {
    pub(in crate::mcp) fn advertised(capabilities: &Value) -> Option<Self> {
        let requested = LISTS.map(|(key, ..)| capabilities[key]["listChanged"] == true);
        requested.contains(&true).then_some(Self(requested))
    }

    pub(crate) fn open(self, id: Value, changes: Changes) -> (Value, Subscription) {
        let mut params = json!({"notifications":{}});
        for (enabled, (_, key, _)) in self.0.into_iter().zip(LISTS) {
            if enabled {
                params["notifications"][key] = Value::Bool(true);
            }
        }
        Era::Stateless.annotate(&mut params);
        let frame =
            json!({"jsonrpc":"2.0","id":id,"method":"subscriptions/listen","params":params});
        (
            frame,
            Subscription {
                id,
                changes,
                requested: self,
                acknowledged: false,
            },
        )
    }
}

pub(crate) struct Subscription {
    id: Value,
    changes: Changes,
    requested: Filter,
    acknowledged: bool,
}

impl Subscription {
    pub(crate) fn cancel(self) -> Value {
        json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":self.id}})
    }

    /// True consumes the terminal reply to the listen request. On stdio
    /// unrelated requests and progress may interleave on the same channel.
    pub(crate) fn receive(&mut self, message: &Value) -> bool {
        if message["jsonrpc"] != "2.0" {
            return false;
        }
        if message.get("id") == Some(&self.id) && message.get("method").is_none() {
            return message.get("error").is_some()
                || (message["result"]["_meta"][ID] == self.id
                    && message["result"]
                        .get("resultType")
                        .is_none_or(|kind| kind == "complete"));
        }
        let params = &message["params"];
        if message.get("id").is_some()
            || message.get("error").is_some()
            || message.get("result").is_some()
            || params["_meta"][ID] != self.id
        {
            return false;
        }
        if !self.acknowledged {
            if message["method"] == ACK && params["notifications"].is_object() {
                self.acknowledged = true;
                for (accepted, (_, key, _)) in self.requested.0.iter_mut().zip(LISTS) {
                    *accepted &= params["notifications"][key] == true;
                }
            }
        } else if self
            .requested
            .0
            .iter()
            .zip(LISTS)
            .any(|(&accepted, (_, _, method))| accepted && message["method"] == method)
        {
            self.changes.observe(message);
        }
        false
    }
}
