//! One projection for a part's tool results. Producers have already enforced
//! their capture and protocol bounds. Charge the bytes this output adds to a
//! JSON string on the wire, including escaping but excluding its two quotes.

use anyhow::{Result, ensure};
use kuru_core::{ContextEstimate, ContextSizing, ToolCall};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{
    redaction::{self, MARKER, TRUNCATED},
    tool_output::ProjectedToolError,
};

#[derive(Clone, Copy)]
pub struct ToolResultBudget(usize);

/// Enough for two full shell streams with worst-case JSON escaping.
pub const RETAINED_TOOL_BYTES: usize = 32 * 1024 * 1024;

pub struct ProjectedToolResult {
    pub output: String,
    /// Only a redacted capture may cross into session-local recovery storage.
    pub retained: Option<String>,
}

impl Default for ToolResultBudget {
    fn default() -> Self {
        Self(8192)
    }
}

impl ToolResultBudget {
    /// Upper bound on the escaped JSON string contents for one receipt.
    pub fn wire_bytes(self) -> usize {
        self.0
    }

    /// Keep a private, already redacted JSON reply intact when its addresses
    /// and continuation cannot survive ordinary text clipping.
    pub fn fits(self, text: &str) -> bool {
        fits(text, self.0, false)
    }

    /// Measure with empty receipts for every proposed ID. Count a byte per
    /// available token for tokenizer estimates and use the same two-byte
    /// ratio as the byte estimator otherwise. Below the metadata floor the
    /// ordinary mandatory-input preflight still has the last word.
    pub fn share(required: &ContextEstimate, calls: usize, summary_growth: u64) -> Self {
        let room = required
            .budget
            .window
            .value
            .saturating_sub(required.budget.output_reserve_tokens)
            .saturating_sub(summary_growth)
            .saturating_sub(required.estimated_input_tokens);
        let bytes = match required.sizing {
            ContextSizing::LegacyByteEstimate | ContextSizing::ConservativeByteFallback => {
                room.saturating_mul(2)
            }
            ContextSizing::O200kBaseEstimate | ContextSizing::MixedNativeEstimate => room,
        };
        let share = bytes / calls.max(1) as u64;
        Self(share.clamp(256, Self::default().0 as u64) as usize)
    }

    /// Only the ToolHost supplies pre-projected values. In particular, never
    /// scan a serialized shell or MCP payload as one unstructured string.
    pub fn project(
        self,
        call: &ToolCall,
        result: &Result<String>,
        from_host: bool,
        id: Option<Uuid>,
    ) -> ProjectedToolResult {
        let project =
            |text: &str| redaction::text(text).unwrap_or_else(|_| "[event detail withheld]".into());
        let page = call.name == "file_read"
            && (call.arguments.get("offset").is_some() || call.arguments.get("limit").is_some());
        let (source, structured) = match result {
            Ok(text) if from_host => (
                text.clone(),
                page || matches!(
                    call.name.as_str(),
                    "shell"
                        | "shell_start"
                        | "shell_poll"
                        | "shell_kill"
                        | "web_fetch"
                        | "web_search"
                        | "ask_user"
                        | "grep"
                        | "glob"
                        | "file_list"
                ) || call.name.starts_with("mcp_"),
            ),
            Ok(text) => (project(text), false),
            Err(error) => match error.downcast_ref::<ProjectedToolError>() {
                Some(error) => match error.application_json() {
                    // ToolHost exposes only the projected application-error
                    // content array. Restore its typed status on actor input.
                    Some(detail) => (format!(r#"{{"content":{detail},"isError":true}}"#), true),
                    None => (format!("ERROR: {error}"), false),
                },
                None => (project(&format!("ERROR: {error:#}")), false),
            },
        };
        if fits(&source, self.0, false) {
            return ProjectedToolResult {
                output: source,
                retained: None,
            };
        }
        // A job poll uses an authorized, revocable cursor. A second,
        // general-purpose result handle could bypass a later shell denial.
        let id = id.filter(|_| call.name != "shell_poll" && source.len() <= RETAINED_TOOL_BYTES);
        let output = if structured && let Ok(value) = serde_json::from_str(&source) {
            // A nonconforming MCP server can return a top-level array or
            // string. Give it a place for metadata without splitting JSON.
            let (fields, bytes) = match value {
                Value::Object(fields) => (fields, source.len()),
                other => (
                    Map::from_iter([("value".into(), other)]),
                    source.len() + r#"{"value":}"#.len(),
                ),
            };
            if page && let Some(result) = self.file_page(&fields, id) {
                return result;
            }
            structured_cut(&call.name, fields, bytes, self.0, id)
        } else {
            let reference = id
                .map(|id| format!(" (result_id={id})"))
                .unwrap_or_default();
            let marker = |n| format!("{TRUNCATED} {n}B omitted{reference}");
            let (head, tail) = edges(&source, self.0 - marker(source.len()).len(), false);
            let cut = marker(source.len() - head.len() - tail.len());
            format!("{head}{cut}{tail}")
        };
        debug_assert!(fits(&output, self.0, false));
        ProjectedToolResult {
            output,
            retained: id.map(|_| source),
        }
    }

    fn file_page(
        self,
        fields: &Map<String, Value>,
        id: Option<Uuid>,
    ) -> Option<ProjectedToolResult> {
        let text = fields.get("text")?.as_str()?;
        let offset = fields.get("offset")?.as_u64()?;
        let lines = fields.get("line_count")?.as_u64()?;
        // Reserve the widest possible metadata before selecting whole lines.
        let mut page = json!({
            "offset": offset, "limit": fields.get("limit")?.as_u64()?, "line_count": lines,
            "next_offset": lines, "omitted_lines": lines, "omitted_bytes": text.len(), "text": "",
        });
        let room = self.0.checked_sub(wire_bytes(&page.to_string(), false))?;
        let prefix = prefix(text, room, true);
        let end = prefix.rfind('\n').map_or(0, |index| index + 1);
        let delivered = prefix[..end].bytes().filter(|b| *b == b'\n').count() as u64;
        let next = offset.checked_add(delivered)?;
        page["text"] = json!(&text[..end]);
        page["next_offset"] = json!(next);
        page["omitted_lines"] = json!(lines.checked_add(1)?.checked_sub(next)?);
        page["omitted_bytes"] = json!(text.len() - end);
        // Only a line that cannot fit by itself needs byte recovery. Normal
        // pages can resume from the file and do not evict effectful captures.
        if end == 0
            && let Some(id) = id
        {
            page["result_id"] = json!(id);
        }
        let output = page.to_string();
        fits(&output, self.0, false).then(|| ProjectedToolResult {
            output,
            retained: (end == 0 && id.is_some()).then(|| text.to_owned()),
        })
    }

    /// Read a page of a retained, already-projected capture. Never project it
    /// again. This also prevents reading a suffix of a redaction marker.
    pub fn read(self, text: &str, offset: usize, limit: usize) -> Result<String> {
        ensure!(
            (1..=text.len() + 1).contains(&offset),
            "result offset is out of range"
        );
        ensure!(
            (1..=Self::default().0).contains(&limit),
            "result limit must be 1..8192 bytes"
        );
        let start = offset - 1;
        ensure!(
            safe_edge(text, start, false) == start,
            "result offset splits UTF-8 or a redaction marker"
        );
        // Account for both a decimal cursor and the four bytes of JSON null.
        let mut page = json!({
            "text": "", "offset": offset, "total_bytes": text.len(),
            "next_offset": text.len().max(1000), "omitted_bytes": text.len()
        });
        let room = self.0.saturating_sub(wire_bytes(&page.to_string(), false));
        let rest = &text[start..];
        let bound = safe_edge(rest, rest.len().min(limit), false);
        let part = prefix(&rest[..bound], room, true);
        ensure!(
            rest.is_empty() || !part.is_empty(),
            "result limit is too small for the next character or marker"
        );
        page["text"] = json!(part);
        let end = start + part.len();
        page["next_offset"] = json!((end < text.len()).then_some(end + 1));
        page["omitted_bytes"] = json!(text.len() - end);
        Ok(page.to_string())
    }
}

// Nested text is escaped into a JSON object and then into the wire string.
// serde_json writes non-ASCII scalars as ordinary UTF-8 in both passes.
fn byte_cost(byte: u8, nested: bool) -> usize {
    match byte {
        b'"' | b'\\' => {
            if nested {
                4
            } else {
                2
            }
        }
        b'\n' | b'\r' | b'\t' | 8 | 12 => {
            if nested {
                3
            } else {
                2
            }
        }
        0..32 => {
            if nested {
                7
            } else {
                6
            }
        }
        _ => 1,
    }
}

fn wire_bytes(text: &str, nested: bool) -> usize {
    text.bytes().map(|b| byte_cost(b, nested)).sum()
}

fn fits(text: &str, room: usize, nested: bool) -> bool {
    text.len() <= room && wire_bytes(text, nested) <= room
}

fn safe_edge(text: &str, at: usize, tail: bool) -> usize {
    let at = if tail {
        text.ceil_char_boundary(at)
    } else {
        text.floor_char_boundary(at)
    };
    for marker in [MARKER, TRUNCATED] {
        let start = text.ceil_char_boundary(at.saturating_sub(marker.len() - 1));
        if let Some(open) = text[start..at].rfind('[') {
            let open = start + open;
            if text[open..].starts_with(marker) && open + marker.len() > at {
                return if tail { open + marker.len() } else { open };
            }
        }
    }
    at
}

fn count_bytes(bytes: impl Iterator<Item = u8>, mut room: usize, nested: bool) -> usize {
    bytes
        .take_while(|byte| {
            let cost = byte_cost(*byte, nested);
            if room < cost {
                return false;
            }
            room -= cost;
            true
        })
        .count()
}

fn prefix(text: &str, room: usize, nested: bool) -> &str {
    let end = count_bytes(text.bytes(), room, nested);
    &text[..safe_edge(text, end, false)]
}

fn edges(text: &str, room: usize, nested: bool) -> (&str, &str) {
    let head = prefix(text, room / 2, nested);
    let tail_bytes = count_bytes(text.bytes().rev(), room - room / 2, nested);
    let start = safe_edge(text, text.len() - tail_bytes, true);
    (head, &text[start..])
}

/// Fit a JSON subtree in a single pass. Use status and cursor fields first,
/// stop at whole array members, and count the bytes of inserted markers
/// separately so the final omission counts source bytes only.
struct JsonRoom {
    left: usize,
    markers: usize,
}

impl JsonRoom {
    fn take(&mut self, value: Value) -> Option<Value> {
        match value {
            Value::String(text) => {
                let available = self.left.checked_sub(4)?;
                let text = if fits(&text, available, true) {
                    text
                } else {
                    let (head, tail) = edges(&text, available.checked_sub(TRUNCATED.len())?, true);
                    self.markers += TRUNCATED.len();
                    format!("{head}{TRUNCATED}{tail}")
                };
                self.left = available - wire_bytes(&text, true);
                Some(Value::String(text))
            }
            Value::Array(values) => {
                self.left = self.left.checked_sub(2)?;
                let mut out = vec![];
                for value in values {
                    let prior = self.left;
                    let prior_markers = self.markers;
                    let fields = value.as_object().map(Map::len);
                    if !out.is_empty() && self.left == 0 {
                        break;
                    }
                    self.left -= usize::from(!out.is_empty());
                    let Some(item) = self.take(value) else {
                        self.left = prior;
                        break;
                    };
                    // A grep match without a path or an MCP text block
                    // without text would look like a delivered record.
                    if fields != item.as_object().map(Map::len) {
                        self.left = prior;
                        self.markers = prior_markers;
                        break;
                    }
                    out.push(item);
                }
                Some(Value::Array(out))
            }
            Value::Object(mut fields) => {
                self.left = self.left.checked_sub(2)?;
                let mut out = Map::new();
                for key in [
                    "success",
                    "exit_code",
                    "isError",
                    "status",
                    "handle",
                    "skipped_bytes",
                    "type",
                    "untrusted",
                    "truncated",
                    "body_bytes",
                    "content_bytes",
                    "offset",
                    "next_offset",
                    "nextCursor",
                    "limit",
                    "omitted",
                ] {
                    if let Some(value) = fields.remove(key) {
                        self.field(&mut out, key.into(), value);
                    }
                }
                for (key, value) in fields {
                    if self.left < 6 {
                        break;
                    }
                    self.field(&mut out, key, value);
                }
                Some(Value::Object(out))
            }
            other => {
                self.left = self.left.checked_sub(other.to_string().len())?;
                Some(other)
            }
        }
    }

    fn field(&mut self, out: &mut Map<String, Value>, key: String, value: Value) {
        let prior = self.left;
        let cost = 5 + wire_bytes(&key, true) + usize::from(!out.is_empty());
        if let Some(room) = self.left.checked_sub(cost) {
            self.left = room;
            if let Some(value) = self.take(value) {
                out.insert(key, value);
            } else {
                self.left = prior;
            }
        }
    }
}

fn structured_cut(
    name: &str,
    mut fields: Map<String, Value>,
    bytes: usize,
    limit: usize,
    id: Option<Uuid>,
) -> String {
    let mut out = json!({"omitted_bytes": bytes});
    if let Some(id) = id {
        out["result_id"] = json!(id);
    }
    if name == "web_search" {
        // Only whole, checked addresses remain useful evidence. Drop
        // the answer when its sources cannot fit the receipt together.
        out["untrusted"] = json!(true);
        out["truncated"] = json!(true);
        let mut urls = Vec::new();
        out["sources"] = json!([]);
        let mut left = limit.saturating_sub(wire_bytes(&out.to_string(), false));
        if let Some(rows) = fields.get("sources").and_then(Value::as_array) {
            for url in rows.iter().filter_map(|source| source["url"].as_str()) {
                let row = json!({"url":url});
                let size = wire_bytes(&row.to_string(), false) + usize::from(!urls.is_empty());
                if size <= left {
                    left -= size;
                    urls.push(row);
                }
            }
        }
        let retained = urls.iter().map(|row| row.to_string().len()).sum::<usize>();
        out["sources"] = Value::Array(urls);
        out["omitted_bytes"] = json!(bytes.saturating_sub(retained));
        return out.to_string();
    }
    let listing = name == "file_list";
    if listing {
        out["entries"] = json!({});
    } else if matches!(name, "grep" | "glob") {
        // Even at the metadata floor, a search still has a matches array.
        out["matches"] = json!([]);
    }
    if matches!(name, "shell" | "shell_start" | "shell_poll" | "shell_kill")
        && let Some(note) = fields.remove("kuru_shell")
        && matches!(
            note.as_str(),
            Some(
                "unrestricted once"
                    | "unrestricted once after possible effects"
                    | "read-only"
                    | "workspace-write"
            )
        )
    {
        out["kuru_shell"] = note;
    }
    let mut room = JsonRoom {
        left: limit.saturating_sub(wire_bytes(&out.to_string(), false)) + 1,
        markers: 0,
    };
    let mut kept = if name == "shell" {
        // Let either stream use room the other one leaves free.
        // Only fixed-width status fields can spend the metadata reservation.
        let mut shell = json!({
            "success": fields.remove("success").filter(Value::is_boolean),
            "exit_code": fields.remove("exit_code").filter(Value::is_number),
            "stdout": "", "stderr": "",
        });
        let streams = ["stdout", "stderr"].map(|key| {
            fields
                .remove(key)
                .filter(Value::is_string)
                .unwrap_or_else(|| json!(""))
        });
        let available = room
            .left
            .saturating_sub(wire_bytes(&shell.to_string(), false));
        let sizes = streams.each_ref().map(|stream| {
            let text = stream.as_str().unwrap_or_default();
            if text.len() > available {
                available
            } else {
                wire_bytes(text, true)
            }
        });
        for (index, stream) in streams.into_iter().enumerate() {
            let other = if index == 0 {
                available.div_ceil(2)
            } else {
                available / 2
            };
            let share = available - sizes[1 - index].min(other);
            let key = ["stdout", "stderr"][index];
            room.left = 4 + share;
            shell[key] = room.take(stream).unwrap_or_else(|| json!(""));
        }
        shell
    } else {
        if name == "web_fetch"
            && let Some(size) = fields.get("content").and_then(Value::as_str).map(str::len)
        {
            let truncated = fields
                .get("truncated")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            fields.insert("content_bytes".into(), json!(size));
            fields.insert("truncated".into(), json!(truncated));
        }
        room.take(Value::Object(fields))
            .unwrap_or_else(|| json!({}))
    };
    let omitted = (bytes + room.markers).saturating_sub(kept.to_string().len());
    if name == "web_fetch"
        && let Some(size) = kept["content"].as_str().map(str::len)
    {
        kept["truncated"] = json!(true);
        kept["content_bytes"] = json!(size);
    }
    out["omitted_bytes"] = json!(omitted);
    if listing {
        out["entries"] = kept;
    } else if let Value::Object(mut fields) = kept {
        if fields.contains_key("matches") {
            out.as_object_mut().unwrap().remove("matches");
        }
        fields.append(out.as_object_mut().unwrap());
        out = Value::Object(fields);
    }
    out.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Uuid = Uuid::nil();

    #[test]
    fn web_search_truncation_preserves_only_whole_source_urls() {
        let long = format!("https://example.test/{}", "abc".repeat(1500));
        let source = json!({"untrusted":true,"truncated":false, "answer":"large".repeat(1234),
            "sources":[{"url":long},{"url":"https://example.test/guide","title":"guide"}]})
        .to_string();
        let budget = ToolResultBudget(256);
        let projected = budget.project(&call("web_search"), &Ok(source), true, Some(ID));
        let reply: Value = serde_json::from_str(&projected.output).unwrap();
        assert!(budget.fits(&projected.output));
        assert!(
            reply["untrusted"] == true
                && reply["truncated"] == true
                && reply.get("answer").is_none()
        );
        assert_eq!(
            reply["sources"],
            json!([{"url":"https://example.test/guide"}])
        );
        assert!(projected.retained.is_some());
    }

    #[test]
    fn shell_poll_clips_with_status_and_never_creates_a_second_handle() {
        let handle = uuid::Uuid::new_v4().to_string();
        let source = json!({"status":"exited","handle":handle,"exit_code":9,"success":false,"skipped_bytes":8,"stdout":"a".repeat(4096),"stderr":"b".repeat(4096)}).to_string();
        let projected =
            ToolResultBudget(256).project(&call("shell_poll"), &Ok(source), true, Some(ID));
        assert!(projected.retained.is_none());
        let reply: Value = serde_json::from_str(&projected.output).unwrap();
        assert_eq!(reply["status"], "exited");
        assert_eq!(reply["handle"], handle);
        assert_eq!(reply["exit_code"], 9);
        assert_eq!(reply["skipped_bytes"], 8);
        assert!(reply.get("result_id").is_none() && reply["omitted_bytes"].as_u64().unwrap() > 0);
    }

    #[test]
    fn public_question_status_and_recovery_survive_a_tight_budget() {
        let source = json!({"status":"answered","answer":"猫".repeat(1200)}).to_string();
        let projection =
            ToolResultBudget(256).project(&call("ask_user"), &Ok(source.clone()), true, Some(ID));
        assert_bounded(&projection.output, 256);
        let metadata: Value = serde_json::from_str(&projection.output).unwrap();
        assert_eq!(metadata["status"], "answered");
        assert_eq!(metadata["result_id"], ID.to_string());
        assert!(metadata["omitted_bytes"].as_u64().unwrap() > 0);
        assert_eq!(projection.retained, Some(source));
    }

    fn call(name: &str) -> ToolCall {
        ToolCall {
            id: "call".into(),
            name: name.into(),
            arguments: json!({}),
        }
    }

    fn assert_bounded(output: &str, limit: usize) {
        let actual = serde_json::to_string(output).unwrap().len() - 2;
        assert!(actual <= limit, "used {actual} of {limit}");
        assert_eq!(wire_bytes(output, false), actual);
        let clean = output.replace(MARKER, "");
        assert!(
            !clean.contains("[RED") && !clean.contains("secret]"),
            "{output}"
        );
    }

    #[test]
    fn every_builtin_and_error_uses_the_same_escaped_byte_budget() {
        let body = format!("HEAD:{MARKER}{}:TAIL", "🪶\n\\\"".repeat(1200));
        let text_tools = [
            "file_read",
            "file_write",
            "file_edit",
            "file_delete",
            "skill_load",
            "peer_send",
            "relate",
            "state_report",
            "remember",
            "a2a_send",
            "dream_suggest",
        ];
        let structured = [
            (
                "shell",
                json!({"success":false,"exit_code":19,"stdout":body,"stderr":body}),
            ),
            (
                "web_fetch",
                json!({"body_bytes":body.len(),"content_bytes":body.len(),"truncated":false,"content":body,"untrusted":true}),
            ),
            (
                "grep",
                json!({"matches":[{"path":"a","text":body,"line":3}],"omitted":{"denied":7}}),
            ),
            ("glob", json!({"matches":[body],"omitted":{"denied":7}})),
            (
                "file_list",
                Value::Object(
                    (0..500)
                        .map(|i| (format!("{i:03}{MARKER}"), json!("file")))
                        .collect(),
                ),
            ),
            (
                "mcp_test",
                json!({"isError":false,"structuredContent":{"status":42,"data":[body]}}),
            ),
        ];
        for limit in [256, 513, 8192] {
            let budget = ToolResultBudget(limit);
            for name in text_tools {
                let projected = budget.project(
                    &call(name),
                    &Ok(body.clone()),
                    name.starts_with("file") || name == "skill_load",
                    Some(ID),
                );
                assert_bounded(&projected.output, limit);
                assert!(
                    projected.output.starts_with("HEAD:") && projected.output.ends_with(":TAIL")
                );
                assert!(projected.output.contains("B omitted"));
                assert_eq!(projected.retained.unwrap(), body);
            }
            for (name, source) in &structured {
                let projected =
                    budget.project(&call(name), &Ok(source.to_string()), true, Some(ID));
                assert_bounded(&projected.output, limit);
                let value: Value = serde_json::from_str(&projected.output).unwrap();
                assert_eq!(value["result_id"], ID.to_string());
                assert!(value["omitted_bytes"].as_u64().unwrap() > 0);
                assert_eq!(projected.retained.unwrap(), source.to_string());
                match *name {
                    "shell" => {
                        assert_eq!(value["exit_code"], 19);
                        assert_eq!(value["success"], false);
                        for key in ["stdout", "stderr"] {
                            let stream = value[key].as_str().unwrap();
                            assert!(stream.starts_with("HEAD:") && stream.ends_with(":TAIL"));
                        }
                    }
                    "web_fetch" => {
                        assert_eq!(value["truncated"], true);
                        assert_eq!(value["untrusted"], true);
                        assert_eq!(
                            value["content_bytes"],
                            value["content"].as_str().unwrap().len()
                        );
                    }
                    "file_list" => assert!(value["entries"].is_object()),
                    "grep" | "glob" => {
                        assert_eq!(value["omitted"]["denied"], 7);
                        assert!(value["matches"].is_array());
                    }
                    _ => {
                        assert_eq!(value["isError"], false);
                        assert_eq!(value["structuredContent"]["status"], 42);
                    }
                }
            }
            for name in text_tools
                .into_iter()
                .chain(structured.iter().map(|(name, _)| *name))
            {
                let error = anyhow::anyhow!("api_key=private-test-value {}", "x".repeat(limit));
                let projected = budget.project(&call(name), &Err(error), false, Some(ID));
                assert_bounded(&projected.output, limit);
                assert!(
                    projected.output.starts_with("ERROR: ")
                        && projected.output.contains("B omitted")
                );
                assert!(!projected.retained.unwrap().contains("private-test-value"));
            }
        }
    }

    #[test]
    fn smallest_share_preserves_wide_status_and_handles_unexpected_fields() {
        let project = |request: ToolCall, source: Value| {
            let result =
                ToolResultBudget(256).project(&request, &Ok(source.to_string()), true, Some(ID));
            assert_bounded(&result.output, 256);
            let page: Value = serde_json::from_str(&result.output).unwrap();
            assert!(page["omitted_bytes"].as_u64().unwrap() > 0);
            assert_eq!(page["result_id"], ID.to_string());
            page
        };
        let escaped = "\0\"\\\n".repeat(1024);
        for code in [json!(i32::MIN), json!(u32::MAX), json!(null)] {
            let shell = project(
                call("shell"),
                json!({
                    "success": false, "exit_code": code, "stdout": escaped, "stderr": escaped, "extra": escaped,
                }),
            );
            assert_eq!(shell["success"], false);
            assert_eq!(shell["exit_code"], code);
            assert!(shell["stdout"].as_str().unwrap().contains(TRUNCATED));
            assert!(shell["stderr"].as_str().unwrap().contains(TRUNCATED));
        }
        for note in [
            "unrestricted once",
            "unrestricted once after possible effects",
            "read-only",
            "workspace-write",
        ] {
            let exception = project(
                call("shell"),
                json!({"success":true, "exit_code":0, "kuru_shell":note, "stdout":escaped, "stderr":escaped}),
            );
            assert_eq!(exception["kuru_shell"], note);
        }
        let malformed = project(
            call("shell"),
            json!({"exit_code":escaped,"stdout":1,"stderr":[]}),
        );
        assert!(malformed["exit_code"].is_null());
        let mut request = call("file_read");
        request.arguments = json!({"offset":100000,"limit":10000});
        let page = project(
            request.clone(),
            json!({
                "text":escaped.replace('\n', ""), "offset":100000, "limit":10000,
                "line_count":100000, "next_offset":null, "omitted_lines":0, "extra":escaped,
            }),
        );
        assert_eq!(page["next_offset"], 100000);
        assert_eq!(page["omitted_lines"], 1);
        project(
            request,
            json!({"offset":u64::MAX,"limit":1,"line_count":u64::MAX,"text":escaped}),
        );
        let web = project(
            call("web_fetch"),
            json!({
                "body_bytes":2097152,"content":escaped,"content_bytes":0,"truncated":1,"untrusted":true
            }),
        );
        assert_eq!(web["content_bytes"], web["content"].as_str().unwrap().len());
        let mcp = project(call("mcp_test"), json!([escaped]));
        assert!(mcp["value"][0].as_str().unwrap().contains(TRUNCATED));
        let mcp = project(call("mcp_test"), json!(escaped));
        assert!(mcp["value"].as_str().unwrap().contains(TRUNCATED));
    }

    #[test]
    fn an_array_cut_never_returns_a_partial_match_or_an_empty_record() {
        let row = json!({"line":3,"path":"name","text":"a complete result"});
        let source = json!({"matches":vec![row; 40],"omitted":{"denied":1}}).to_string();
        for limit in 256..384 {
            let result =
                ToolResultBudget(limit).project(&call("grep"), &Ok(source.clone()), true, Some(ID));
            assert_bounded(&result.output, limit);
            let page: Value = serde_json::from_str(&result.output).unwrap();
            let matches = page["matches"].as_array().unwrap();
            assert!(!matches.is_empty());
            assert!(matches.iter().all(|item| item["line"] == 3
                && item["path"] == "name"
                && item["text"].is_string()));
        }
    }

    #[test]
    fn real_wire_cost_and_boundaries_hold_for_control_bytes_and_adjacent_markers() {
        let text = format!(
            "{}🪶{MARKER}{MARKER}:END",
            (0..128).map(char::from).collect::<String>()
        );
        let nested = serde_json::to_string(&text).unwrap();
        assert_eq!(wire_bytes(&text, true) + 4, wire_bytes(&nested, false));
        for index in 0..text.len() {
            let start = safe_edge(&text, index, true);
            let end = safe_edge(&text, index, false);
            assert!(text.is_char_boundary(start) && text.is_char_boundary(end));
            assert!(end <= index && index <= start);
            if start != end {
                assert!(matches!(&text[end..start], "🪶" | MARKER));
            }
        }
    }

    #[test]
    fn a_line_too_large_to_deliver_keeps_its_offset_and_can_be_read_by_byte() {
        let mut request = call("file_read");
        request.arguments = json!({"offset": 7, "limit":1});
        let line = format!("{}{}\n", "🪶".repeat(80), MARKER.repeat(20));
        let source = json!({"text":line,"offset":7,"limit":1,"line_count":7,"omitted_lines":0,"next_offset":null});
        let budget = ToolResultBudget(256);
        let result = budget.project(&request, &Ok(source.to_string()), true, Some(ID));
        let output: Value = serde_json::from_str(&result.output).unwrap();
        assert_eq!(output["text"], "");
        assert_eq!(output["next_offset"], 7);
        assert_eq!(output["omitted_lines"], 1);
        assert_eq!(output["omitted_bytes"], line.len());
        assert_eq!(output["result_id"], ID.to_string());
        let retained = result.retained.unwrap();
        let mut read = String::new();
        loop {
            let chunk = budget.read(&retained, read.len() + 1, 41).unwrap();
            assert_bounded(&chunk, 256);
            let page: Value = serde_json::from_str(&chunk).unwrap();
            read.push_str(page["text"].as_str().unwrap());
            if page["next_offset"].is_null() {
                break;
            }
            assert_eq!(page["next_offset"], read.len() + 1);
        }
        assert_eq!(read, line);
        for (offset, limit) in [
            (0, 1),
            (2, 8),
            (321, 3),
            (325, 64),
            (1, 0),
            (1, 8193),
            (retained.len() + 2, 8),
        ] {
            assert!(budget.read(&retained, offset, limit).is_err());
        }
    }
}
