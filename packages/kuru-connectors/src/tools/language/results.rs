//! Never pass raw LSP JSON, markup links, diagnostic relatedInformation or
//! server-defined data through to the tool receipt.
use super::*;

const ROWS: usize = 128;
const BYTES: usize = 128 * 1024;
const FIELD: usize = 8192;

#[derive(Default)]
pub(super) struct Rows {
    pub(super) items: Vec<Value>,
    pub(super) omitted: usize,
    bytes: usize,
}

impl Rows {
    fn push(&mut self, value: Value) {
        if self.items.len() < ROWS
            && let Ok(len) = redaction::json_size(&value)
            && self.bytes + len <= BYTES
        {
            self.bytes += len;
            self.items.push(value);
        } else {
            self.omitted += 1;
        }
    }
}

fn start(range: &Value) -> Option<Value> {
    let coordinate = |name: &str| -> Option<u32> {
        u32::try_from(range["start"][name].as_u64()?)
            .ok()?
            .checked_add(1)
    };
    Some(json!({"line":coordinate("line")?,"column":coordinate("character")?}))
}

const HIDDEN: &str = "[path]";

/// Whether an absolute path begins here.
fn begins_path(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    let unix = bytes.first() == Some(&b'/')
        && bytes
            .get(1)
            .is_some_and(|next| !next.is_ascii_whitespace() && !matches!(next, b'/' | b'*' | b'>'));
    let share = rest.starts_with(r"\\") && bytes.get(2).is_some_and(u8::is_ascii_alphanumeric);
    let drive = bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && bytes.get(1) == Some(&b':')
        && matches!(bytes.get(2), Some(b'/' | b'\\'));
    unix || share || drive
}

/// Free text can name a file that nobody checked against the project or its
/// permissions. Hide absolute paths and keep the rest of the message.
fn without_paths(text: &str) -> String {
    let opens = |c: char| c.is_whitespace() || "'\"`([{=,;|:<".contains(c);
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    let mut previous = ' ';
    while let Some(next) = rest.chars().next() {
        // File URIs also follow Markdown markers and Unicode punctuation.
        // Avoid treating the tail of a word such as "profile:" as a scheme.
        let link = matches!(next, 'f' | 'F')
            && !previous.is_alphanumeric()
            && previous != '_'
            && rest
                .get(..5)
                .is_some_and(|s| s.eq_ignore_ascii_case("file:"));
        if link || (opens(previous) && begins_path(rest)) {
            let end = match previous {
                '\'' | '"' | '`' => rest.find([previous, '\n']),
                '<' => rest.find(['>', '\n']),
                // Punctuation inside a URI can precede more private components.
                // Keep closing Markdown and prose punctuation at its edge.
                _ if link => {
                    let token = rest
                        .split(|c: char| c.is_whitespace() || "'\"`<>".contains(c))
                        .next()
                        .unwrap_or(rest);
                    Some(token.trim_end_matches([')', ']', '}', ',', ';', '|']).len())
                }
                _ => rest.find(|c: char| c.is_whitespace() || "'\"`()]},;|<>".contains(c)),
            }
            .unwrap_or(rest.len());
            shown.push_str(HIDDEN);
            rest = &rest[end..];
            previous = ']';
            continue;
        }
        shown.push(next);
        previous = next;
        rest = &rest[next.len_utf8()..];
    }
    shown
}

fn description(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    (text.len() <= FIELD).then(|| without_paths(text))
}

fn hover(value: &Value, rows: &mut Rows) {
    if let Some(pieces) = value.as_array() {
        for piece in pieces {
            hover(piece, rows);
        }
    } else if let Some(text) = description(if value.is_object() {
        &value["value"]
    } else {
        value
    }) {
        rows.push(json!({"text":text}));
    } else {
        rows.omitted += 1;
    }
}

fn diagnostic(item: &Value) -> Option<Value> {
    let mut row = start(&item["range"])?;
    let message = description(&item["message"])?;
    row["message"] = json!(message);
    if let Some(links) = item["relatedInformation"].as_array()
        && !links.is_empty()
    {
        row["related_omitted"] = json!(links.len());
    }
    row["severity"] = json!(match item["severity"].as_u64().unwrap_or(1) {
        1 => "error",
        2 => "warning",
        3 => "information",
        4 => "hint",
        _ => return None,
    });
    Some(row)
}

pub(super) fn diagnostics(value: &Value) -> Result<Rows> {
    let mut rows = Rows::default();
    for item in value.as_array().context("missing language diagnostics")? {
        if let Some(row) = diagnostic(item) {
            rows.push(row);
        } else {
            rows.omitted += 1;
        }
    }
    Ok(rows)
}

struct Candidate {
    uri: Option<String>,
    row: Value,
}

fn location(value: &Value, symbol: bool) -> Option<Candidate> {
    let entry = value.get("location").unwrap_or(value);
    let (uri, range) = if let Some(uri) = entry.get("targetUri") {
        (Some(uri.as_str()?), &entry["targetSelectionRange"])
    } else if let Some(uri) = entry.get("uri") {
        (Some(uri.as_str()?), &entry["range"])
    } else if symbol && value.get("location").is_none() {
        (None, &value["range"])
    } else {
        return None;
    };
    if uri.is_some_and(|uri| uri.len() > FIELD) {
        return None;
    }
    let mut row = start(range)?;
    if symbol {
        row["name"] = json!(description(&value["name"])?);
        row["kind"] = json!(value["kind"].as_u64()?);
    }
    Some(Candidate {
        uri: uri.map(str::to_owned),
        row,
    })
}

fn locations(value: &Value, symbols: bool, out: &mut Vec<Candidate>, omitted: &mut usize) {
    if let Some(items) = value.as_array() {
        for item in items {
            locations(item, symbols, out, omitted);
        }
    } else {
        if out.len() < ROWS
            && let Some(candidate) = location(value, symbols)
        {
            out.push(candidate);
        } else {
            *omitted += 1;
        }
        if symbols && let Some(children) = value.get("children") {
            locations(children, true, out, omitted);
        }
    }
}

impl FileTools {
    fn checked_location(&self, uri: &str) -> Option<ProjectRelativeTarget> {
        let url = Url::parse(uri).ok()?;
        if url.scheme() != "file"
            || url.has_host()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return None;
        }
        let root = Url::from_directory_path(&self.root)
            .ok()?
            .to_file_path()
            .ok()?;
        let path = url.to_file_path().ok()?;
        let relative = path.strip_prefix(root).ok()?.to_str()?;
        let target = self.validated_permission_target(relative, false).ok()?;
        // Authorization also supports not-yet-created edit targets. A
        // navigation result, in contrast, must name a regular file.
        self.directory
            .symlink_metadata(relative)
            .ok()?
            .is_file()
            .then_some(target)
    }
}

impl ToolHost {
    pub(super) async fn language_results(
        &self,
        operation: Lookup,
        source: &ProjectRelativeTarget,
        args: &Value,
        answer: Value,
    ) -> Result<(Rows, Vec<ProjectRelativeTarget>)> {
        let mut rows = Rows::default();
        if answer.is_null() {
            return Ok((rows, Vec::new()));
        }
        match operation {
            Lookup::Diagnostics => return Ok((diagnostics(&answer)?, Vec::new())),
            Lookup::Hover => {
                hover(&answer["contents"], &mut rows);
                return Ok((rows, Vec::new()));
            }
            _ => {}
        }
        let mut candidates = Vec::new();
        locations(
            &answer,
            operation == Lookup::Symbols,
            &mut candidates,
            &mut rows.omitted,
        );
        let local = source.clone();
        let candidates = self
            .files
            .run_blocking(move |files| {
                Ok(candidates
                    .into_iter()
                    .map(|candidate| {
                        let target = match candidate.uri {
                            Some(uri) => files.checked_location(&uri),
                            None => Some(local.clone()),
                        };
                        (target, candidate.row)
                    })
                    .collect::<Vec<_>>())
            })
            .await?;
        let mut access = BTreeMap::new();
        for (target, mut row) in candidates {
            let Some(target) = target else {
                rows.omitted += 1;
                continue;
            };
            if &target != source && !access.contains_key(&target) {
                // A peer cannot create a stream of permission prompts. Only
                // return separately authorized files. A protected name or
                // an unanswered ask contributes solely to the omission count.
                let allowed = matches!(
                    self.authorize_search_candidate(NativeTool::Lsp, &target, args, None)
                        .await?,
                    SearchCandidateAccess::Allowed
                );
                access.insert(target.clone(), allowed);
            }
            if access.get(&target) == Some(&false) {
                rows.omitted += 1;
                continue;
            }
            row["path"] = json!(target.as_str());
            rows.push(row);
        }
        let targets = access
            .into_iter()
            .filter_map(|(target, ok)| ok.then_some(target))
            .collect::<Vec<_>>();
        Ok((rows, targets))
    }
}

pub(super) fn introduced(before: &Value, after: &Value) -> Result<Value> {
    let before = diagnostics(before)?;
    let mut after = diagnostics(after)?;
    ensure!(before.omitted == 0, "earlier diagnostics incomplete");
    // Subtract a multiset of messages, irrespective of line shifts. Adding
    // a second occurrence of the same warning still contributes one result.
    let identity = |row: &Value| {
        (
            row["severity"].as_str().unwrap_or_default().to_owned(),
            row["message"].as_str().unwrap_or_default().to_owned(),
        )
    };
    let mut prior = BTreeMap::new();
    for row in before.items {
        *prior.entry(identity(&row)).or_insert(0usize) += 1;
    }
    after.items.retain(|row| {
        if !matches!(row["severity"].as_str(), Some("error" | "warning")) {
            return false;
        }
        if let Some(count) = prior.get_mut(&identity(row))
            && *count > 0
        {
            *count -= 1;
            return false;
        }
        true
    });
    Ok(json!({"new_diagnostics":after.items,"omitted":after.omitted}))
}

#[cfg(test)]
#[test]
fn messages_keep_everything_except_absolute_paths() {
    for (text, shown) in [
        (
            "Cannot find module './foo' or '../a/b'",
            "Cannot find module './foo' or '../a/b'",
        ),
        (
            "expected `i32 / u8`, found a // comment",
            "expected `i32 / u8`, found a // comment",
        ),
        (
            "see https://example.test/a/b",
            "see https://example.test/a/b",
        ),
        (
            r"unknown escape \d in and/or",
            r"unknown escape \d in and/or",
        ),
        ("defined in /home/me/x.rs:3", "defined in [path]"),
        (
            "'/home/me/two words.ts' has no export",
            "'[path]' has no export",
        ),
        ("root=/srv/app, then", "root=[path], then"),
        (r"at C:\Users\me\x.ts(3,4)", "at [path](3,4)"),
        (r"from \\server\share\x", "from [path]"),
        ("see FILE:///hidden.rs#L3 for more", "see [path] for more"),
        ("[link](file:///hidden.rs)", "[link]([path])"),
        ("[doc](file:///a(b)/hidden.rs)", "[doc]([path])"),
        ("See <file:///hidden.rs>", "See <[path]>"),
        ("See <FiLe:///a(b)/hidden.rs>!", "See <[path]>!"),
        (
            "Also [/not-public] and </root/key>",
            "Also [[path]] and <[path]>",
        ),
        (
            "→file:///hidden.rs | ![src](<file:///a,b/hidden.rs>)",
            "→[path] | ![src](<[path]>)",
        ),
        (
            "profile: local, my_file: true",
            "profile: local, my_file: true",
        ),
        ("", ""),
    ] {
        assert_eq!(without_paths(text), shown, "{text}");
    }
    assert_eq!(description(&json!("x".repeat(FIELD + 1))), None);
    // An earlier message that names a path no longer voids the comparison.
    let row = |line: u32, message: &str| json!({"range":{"start":{"line":line,"character":0}},"severity":1,"message":message});
    let known = "mismatched types, see /home/me/x.rs";
    let compared = introduced(
        &json!([row(1, known)]),
        &json!([row(4, known), row(6, "Cannot find module './foo'")]),
    )
    .unwrap();
    assert_eq!(compared["omitted"], 0);
    let found = compared["new_diagnostics"].as_array().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["message"], "Cannot find module './foo'");
}
