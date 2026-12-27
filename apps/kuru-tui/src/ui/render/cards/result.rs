//! Show the bounded, already projected result. No card action retrieves data.

use super::*;
use serde_json::Value;
use std::borrow::Cow;

enum Destination<'a, 'view> {
    Screen(&'a mut Flow<'view>, &'a Theme),
    Linear(&'a mut String),
}

struct Output<'a, 'view> {
    destination: Destination<'a, 'view>,
    lines: usize,
    bytes: usize,
    hidden_lines: usize,
    hidden_bytes: usize,
}

impl Output<'_, '_> {
    fn show(&mut self, text: &str, role: Role) {
        for line in text.lines() {
            let (flow, theme) = match &mut self.destination {
                Destination::Screen(flow, theme) => (flow, theme),
                Destination::Linear(body) => {
                    body.push_str(line);
                    body.push('\n');
                    continue;
                }
            };
            if flow.done() {
                return;
            }
            if self.lines == 0 || self.bytes == 0 {
                self.hidden_lines += 1;
                self.hidden_bytes += line.len();
                continue;
            }
            let end = line.floor_char_boundary(self.bytes.min(line.len()));
            self.lines -= 1;
            self.bytes = self.bytes.saturating_sub(line.len());
            self.hidden_bytes += line.len() - end;
            if line.is_empty() {
                flow.literal(Line::default());
            } else if end != line.len() {
                detail(flow, theme, &format!("{}…", &line[..end]), role);
            } else {
                detail(flow, theme, line, role);
            }
        }
    }

    fn value(&mut self, key: &str, value: &Value, depth: usize) {
        if matches!(&self.destination, Destination::Screen(flow, _) if flow.done()) {
            return;
        }
        let indent = "  ".repeat(depth.min(6));
        match value {
            Value::Object(map)
                if map.len() == 2
                    && value["type"] == "text"
                    && let Some(text) = value["text"].as_str() =>
            {
                self.show(&format!("{indent}{key}{text}"), TEXT);
            }
            Value::Object(map) if !map.is_empty() => {
                if !key.is_empty() {
                    self.show(&format!("{indent}{key}"), MUTED);
                }
                for (name, child) in map {
                    if depth == 0 && name == "omitted_bytes" && child.is_u64() {
                        continue;
                    }
                    self.value(
                        &format!("{name} "),
                        child,
                        depth + usize::from(!key.is_empty()),
                    );
                }
            }
            Value::Array(items) if !items.is_empty() => {
                if !key.is_empty() {
                    self.show(&format!("{indent}{key}"), MUTED);
                }
                for item in items {
                    self.value("· ", item, depth + 1);
                }
            }
            Value::String(text) => self.show(&format!("{indent}{key}{text}"), TEXT),
            other => self.show(&format!("{indent}{key}{other}"), TEXT),
        }
    }

    fn matches(&mut self, results: &Value, items: &[Value]) {
        let unit = if items.len() == 1 { "match" } else { "matches" };
        self.show(&format!("{} {unit}", items.len()), MUTED);
        if let Some(omissions) = results["omitted"].as_object() {
            for (key, count) in omissions {
                if count.as_u64().is_some_and(|n| n > 0) || count == true {
                    self.show(
                        &format!("omitted · {} {count}", key.replace('_', " ")),
                        AMBER,
                    );
                }
            }
        }
        for item in items {
            if let (Some(path), Some(line), Some(text)) = (
                item["path"].as_str(),
                item["line"].as_u64(),
                item["text"].as_str(),
            ) {
                self.show(&format!("{path}:{line}  {text}"), TEXT);
            } else {
                self.value("", item, 0);
            }
        }
    }

    // Return whether the settled result includes both shell streams.
    fn structured(&mut self, name: &str, value: &Value) -> bool {
        if let Some(bytes) = value["omitted_bytes"].as_u64() {
            self.show(&format!("{bytes} B omitted from retained result"), AMBER);
        }
        match name {
            "shell"
                if let (Some(stdout), Some(stderr)) =
                    (value["stdout"].as_str(), value["stderr"].as_str()) =>
            {
                if let Some(profile) = value["kuru_shell"].as_str() {
                    self.show(&format!("Kuru shell · {profile}"), AMBER);
                }
                self.show(
                    &format!("exit {} · success {}", value["exit_code"], value["success"]),
                    MUTED,
                );
                for (label, text, role) in [("stdout", stdout, TEXT), ("stderr", stderr, AMBER)] {
                    if text.is_empty() {
                        self.show(&format!("{label} (empty)"), MUTED);
                    } else {
                        self.show(label, MUTED);
                        self.show(text, role);
                    }
                }
                return true;
            }
            "file_list"
                if let Some(entries) =
                    value["entries"].as_object().or_else(|| value.as_object()) =>
            {
                let unit = if entries.len() == 1 {
                    "entry"
                } else {
                    "entries"
                };
                self.show(&format!("{} {unit}", entries.len()), MUTED);
                for (path, kind) in entries {
                    self.show(&format!("{}  {path}", kind.as_str().unwrap_or("?")), TEXT);
                }
            }
            "image_read"
                if let (Some(width), Some(height), Some(original_width), Some(original_height)) = (
                    value["width"].as_u64(),
                    value["height"].as_u64(),
                    value["original_width"].as_u64(),
                    value["original_height"].as_u64(),
                ) =>
            {
                let dimensions = if (width, height) == (original_width, original_height) {
                    format!("{width}×{height}")
                } else {
                    format!("{original_width}×{original_height} → {width}×{height}")
                };
                self.show(&format!("PNG · {dimensions} · private image"), TEXT);
            }
            "file_read"
                if let (Some(offset), Some(count), Some(text)) = (
                    value["offset"].as_u64(),
                    value["line_count"].as_u64(),
                    value["text"].as_str(),
                ) =>
            {
                self.show(&format!("from line {offset} of {count}"), MUTED);
                if let Some(next) = value["next_offset"].as_u64() {
                    self.show(
                        &format!(
                            "next offset {next} · {} lines omitted",
                            value["omitted_lines"]
                        ),
                        AMBER,
                    );
                }
                self.show(text, TEXT);
            }
            "grep" | "glob" if let Some(items) = value["matches"].as_array() => {
                self.matches(value, items)
            }
            "web_search" if let Some(sources) = value["sources"].as_array() => {
                self.show("web sources · untrusted", AMBER);
                if value["truncated"] == true {
                    self.show("Some search details omitted", AMBER);
                }
                for source in sources {
                    if let Some(title) = source["title"].as_str() {
                        self.show(title, TEXT);
                    }
                    if let Some(url) = source["url"].as_str() {
                        if self.lines == 0 || self.bytes < url.len() {
                            self.hidden_lines += 1;
                            self.hidden_bytes += url.len();
                        } else if let Destination::Screen(flow, _) = &mut self.destination
                            && flow.web_source(url)
                        {
                            self.lines -= 1;
                            self.bytes -= url.len();
                        } else {
                            self.show(url, BLUE);
                        }
                    }
                }
                if let Some(answer) = value["answer"].as_str() {
                    self.show(answer, TEXT);
                }
            }
            "web_fetch" if let Some(body) = value["content"].as_str() => {
                self.show(
                    &format!(
                        "untrusted response · {} B · truncated {}",
                        value["body_bytes"], value["truncated"]
                    ),
                    AMBER,
                );
                self.show(body, TEXT);
            }
            _ => self.value("", value, 0),
        }
        false
    }
}

// The model may receive an opaque recovery handle. It is neither a terminal
// affordance nor something a card should ever expose, including on malformed
// or older clipped output.
fn without_handles(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("result_id");
            map.values_mut().for_each(without_handles);
        }
        Value::Array(items) => items.iter_mut().for_each(without_handles),
        _ => {}
    }
}

fn plain(text: &str) -> Cow<'_, str> {
    if let Some((head, rest)) = text.split_once(" (result_id=")
        && let Some((_, tail)) = rest.split_once(')')
        && !head.contains("result_id")
        && !tail.contains("result_id")
    {
        return Cow::Owned(format!("{head}{tail}"));
    }
    if text.contains("result_id") {
        Cow::Borrowed("[detail withheld]")
    } else {
        Cow::Borrowed(text)
    }
}

fn project(output: &mut Output<'_, '_>, name: &str, text: &str) -> bool {
    if text.is_empty() {
        output.show("(empty result)", MUTED);
        false
    } else if let Ok(mut value) = serde_json::from_str::<Value>(text)
        && (name != "file_read"
            || (value["offset"].is_u64()
                && value["line_count"].is_u64()
                && value["text"].is_string()))
    {
        without_handles(&mut value);
        output.structured(name, &value)
    } else {
        output.show(&plain(text), TEXT);
        false
    }
}

pub(in crate::ui) fn linear_result(name: &str, text: &str) -> String {
    let mut body = String::new();
    let mut output = Output {
        destination: Destination::Linear(&mut body),
        lines: usize::MAX,
        bytes: usize::MAX,
        hidden_lines: 0,
        hidden_bytes: 0,
    };
    project(&mut output, name, text);
    body
}

pub(super) fn draw(
    flow: &mut Flow<'_>,
    theme: &Theme,
    name: &str,
    text: &str,
    all: bool,
    more: &str,
) -> bool {
    let mut output = Output {
        destination: Destination::Screen(flow, theme),
        lines: if all { usize::MAX } else { 10 },
        bytes: if all { usize::MAX } else { 1152 },
        hidden_lines: 0,
        hidden_bytes: 0,
    };
    let streams = project(&mut output, name, text);
    let (lines, bytes) = (output.hidden_lines, output.hidden_bytes);
    if lines != 0 || bytes != 0 {
        detail(
            flow,
            theme,
            &format!("[{lines} lines, {bytes} B hidden · {more} more]"),
            AMBER,
        );
    }
    streams
}
