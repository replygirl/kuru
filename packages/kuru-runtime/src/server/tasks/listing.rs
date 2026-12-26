//! Bounded newest-first selection over a single immutable main revision.
use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{cmp::Reverse, collections::BTreeMap};

type Order = (Reverse<u64>, String);

// Leave room for the caller's RPC ID, cursor and framing in the connector's
// existing response envelope. Never split a message between pages.
const PAGE_BYTES: usize = kuru_connectors::MAX_BYTES - MAX_REQUEST_BYTES - 1024;

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Query {
    context_id: Option<String>,
    status: Option<String>,
    status_timestamp_after: Option<String>,
    page_size: Option<u32>,
    include_artifacts: Option<bool>,
    history_length: Option<u32>,
    #[serde(skip_serializing)]
    page_token: Option<String>,
}

impl Query {
    fn parse(params: &Value) -> Result<Self, Failure> {
        let query: Self = if params.is_null() {
            Self::default()
        } else {
            serde_json::from_value(params.clone()).map_err(|_| Failure::Invalid)?
        };
        if query
            .context_id
            .as_ref()
            .is_some_and(|id| id.trim().is_empty() || id.len() > 256)
            || !matches!(query.page_size, None | Some(1..=100))
            || !matches!(
                query.status.as_deref(),
                None | Some(
                    "TASK_STATE_SUBMITTED"
                        | "TASK_STATE_WORKING"
                        | "TASK_STATE_COMPLETED"
                        | "TASK_STATE_FAILED"
                        | "TASK_STATE_CANCELED"
                        | "TASK_STATE_INPUT_REQUIRED"
                        | "TASK_STATE_REJECTED"
                        | "TASK_STATE_AUTH_REQUIRED"
                )
            )
        {
            return Err(Failure::Invalid);
        }
        Ok(query)
    }

    // The token detects mismatched filter/endpoint use. Every task is
    // independently authorized even when the caller supplies a cursor.
    fn token(&self, target: Option<&str>, order: &Order) -> Result<String> {
        let checksum: String = Sha256::digest(serde_json::to_vec(&(self, target, order))?)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Ok(format!("{:016x}/{}/{checksum}", order.0.0, order.1))
    }

    fn cursor(&self, target: Option<&str>) -> Result<Option<Order>, Failure> {
        let Some(token) = self.page_token.as_ref().filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        let mut fields = token.split('/');
        let stamp = fields
            .next()
            .and_then(|n| u64::from_str_radix(n, 16).ok())
            .ok_or(Failure::Invalid)?;
        let id = fields
            .next()
            .filter(|s| s.len() <= 256)
            .ok_or(Failure::Invalid)?;
        let order = (Reverse(stamp), id.to_owned());
        if *token != self.token(target, &order)? {
            return Err(Failure::Invalid);
        }
        Ok(Some(order))
    }
}

impl Tasks {
    pub(super) async fn list(
        &self,
        target: Option<&str>,
        params: &Value,
    ) -> Result<Value, Failure> {
        let query = Query::parse(params)?;
        let history = history_length(params, 0)?;
        let cursor = query.cursor(target)?;
        let size = query.page_size.unwrap_or(50) as usize;
        let artifacts = query.include_artifacts.unwrap_or(false);
        let after = query
            .status_timestamp_after
            .as_deref()
            .map(|ts| OffsetDateTime::parse(ts, &Rfc3339).map(|t| t.unix_timestamp_nanos()))
            .transpose()
            .map_err(|_| Failure::Invalid)?;
        let before = self.active(target);
        Ok(self
            .store
            .memory()
            .with_state_read_cut(async |cut| {
                let running = self.active(target);
                let live = |task: &Task| before.iter().chain(&running).any(|job| job.id == task.id);
                let mut window = BTreeMap::new();
                let mut total = 0u64;
                let mut more = false;
                self.store
                    .visit(cut, target, |task| {
                        if query
                            .context_id
                            .as_ref()
                            .is_some_and(|id| id != &task.context)
                            || query
                                .status
                                .as_deref()
                                .is_some_and(|s| s != state(&task, live(&task)))
                            || after.is_some_and(|t| i128::from(task.updated_ns) < t)
                        {
                            return;
                        }
                        total += 1;
                        let key = (Reverse(task.updated_ns), task.id.clone());
                        if cursor.as_ref().is_some_and(|p| p >= &key) {
                            return;
                        }
                        window.insert(key, task);
                        if window.len() > size {
                            more = true;
                            window.pop_last();
                        }
                    })
                    .await?;
                let mut rows = Vec::new();
                let mut last = None;
                let mut bytes = 0;
                for (key, task) in window {
                    let mut row = if history != 0 {
                        let full = self
                            .store
                            .read(cut, &task.id, target)
                            .await?
                            .context("selected task unavailable")?;
                        render(&full, live(&task), history, artifacts)?
                    } else {
                        render(&task, live(&task), 0, artifacts)?
                    };
                    let mut cost = serde_json::to_vec(&row)?.len();
                    if cost > PAGE_BYTES {
                        // A history request is a maximum. Return the status and
                        // let GetTask retrieve an individually large result.
                        row = render(&task, live(&task), 0, artifacts)?;
                        cost = serde_json::to_vec(&row)?.len();
                    }
                    ensure!(
                        cost <= PAGE_BYTES,
                        "agent task metadata exceeds the page limit"
                    );
                    if bytes + cost > PAGE_BYTES {
                        more = true;
                        break;
                    }
                    bytes += cost;
                    rows.push(row);
                    last = Some(key);
                }
                let token = if more {
                    query.token(target, last.as_ref().context("missing task continuation")?)?
                } else {
                    String::new()
                };
                Ok(json!({"tasks":rows,"totalSize":total,"pageSize":size,"nextPageToken":token}))
            })
            .await?)
    }
}
