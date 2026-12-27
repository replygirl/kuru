//! Recognize selections in the original local draft exactly once. Fetched
//! content goes straight to the admitted turn, never through command parsing.
use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use kuru_connectors::{ApprovalSender, McpInput};
use kuru_core::PermissionSelector;
use kuru_memory::MAX_COMPOSER_INPUT_BYTES;
use kuru_runtime::{CancellationToken, Harness};

const MARKER: &str = "[[mcp:";
const MAX_RESOURCES: usize = 8;
const USAGE: &str = r#"Use /mcp prompt ALIAS NAME {"argument":"value"}"#;

#[derive(Debug)]
pub(crate) struct Prepared {
    pub session: String,
    pub draft: String,
    pub expanded: String,
}

pub(super) enum Selection {
    Resources(Vec<(String, String)>),
    Prompt {
        alias: String,
        name: String,
        arguments: BTreeMap<String, String>,
    },
}

pub(super) fn prompt_args(draft: &str) -> Option<&str> {
    let args = draft
        .strip_prefix("/mcp ")?
        .trim_start()
        .strip_prefix("prompt")?;
    (args.is_empty() || args.starts_with(char::is_whitespace)).then(|| args.trim())
}

pub(super) fn selected(draft: &str) -> bool {
    if draft.starts_with(['/', '!']) {
        prompt_args(draft).is_some()
    } else {
        resource_starts(draft).next().is_some()
    }
}

// Use the same Markdown parser as the transcript, including fenced and
// indented code. Ordinary drafts never allocate a parser.
fn resource_starts(text: &str) -> impl Iterator<Item = usize> + '_ {
    use pulldown_cmark::{Event, Parser, Tag};
    let mut code = text.contains(MARKER).then(|| {
        Parser::new(text)
            .into_offset_iter()
            .filter_map(|(event, span)| {
                matches!(event, Event::Code(_) | Event::Start(Tag::CodeBlock(_))).then_some(span)
            })
            .peekable()
    });
    text.match_indices(MARKER).filter_map(move |(offset, _)| {
        let ranges = code.as_mut()?;
        while ranges.next_if(|span| span.end <= offset).is_some() {}
        (!text[..offset].ends_with('\\')
            && !ranges.peek().is_some_and(|span| span.contains(&offset)))
        .then_some(offset + MARKER.len())
    })
}

fn arguments(text: &str) -> Result<BTreeMap<String, String>> {
    use serde::de::{Deserializer, Error, MapAccess, Visitor};
    struct UniqueStrings;
    impl<'de> Visitor<'de> for UniqueStrings {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("an object with distinct string arguments")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut values = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if values.insert(key, value).is_some() {
                    return Err(M::Error::custom("duplicate argument"));
                }
            }
            Ok(values)
        }
    }
    let mut input = serde_json::Deserializer::from_str(text);
    let values = input.deserialize_map(UniqueStrings).ok().context(USAGE)?;
    input.end().ok().context(USAGE)?;
    Ok(values)
}

impl Selection {
    pub(super) fn parse(draft: &str) -> Result<Option<Self>> {
        if let Some(args) = prompt_args(draft) {
            let (alias, rest) = args.split_once(char::is_whitespace).context(USAGE)?;
            let rest = rest.trim_start();
            let (name, args) = if rest.starts_with('"') {
                let mut input = serde_json::Deserializer::from_str(rest).into_iter::<String>();
                let name = input.next().and_then(Result::ok).context(USAGE)?;
                (name, &rest[input.byte_offset()..])
            } else {
                let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                (name.to_owned(), args)
            };
            ensure!(!name.is_empty(), USAGE);
            let arguments = if args.trim().is_empty() {
                BTreeMap::new()
            } else {
                arguments(args)?
            };
            return Ok(Some(Self::Prompt {
                alias: alias.to_owned(),
                name,
                arguments,
            }));
        }
        if draft.starts_with(['/', '!']) {
            return Ok(None);
        }
        let mut resources = Vec::new();
        for start in resource_starts(draft) {
            const HELP: &str = "Use [[mcp:ALIAS:URI]] to select a listed resource";
            let body = &draft[start..];
            let end = body.find("]]").context(HELP)?;
            let end = end + body[end + 2..].bytes().take_while(|&c| c == b']').count();
            ensure!(!body[..end].contains(MARKER), HELP);
            let (alias, uri) = body[..end].split_once(':').context(HELP)?;
            let address = (alias.to_owned(), uri.to_owned());
            if !resources.contains(&address) {
                ensure!(
                    resources.len() < MAX_RESOURCES,
                    "Select up to {MAX_RESOURCES} MCP resources"
                );
                PermissionSelector::McpResource {
                    alias: address.0.clone(),
                    uri: address.1.clone(),
                }
                .validate()?;
                resources.push(address);
            }
        }
        Ok((!resources.is_empty()).then_some(Self::Resources(resources)))
    }

    pub(super) async fn prepare(
        self,
        draft: String,
        harness: &Harness,
        cancellation: &CancellationToken,
        approval: &ApprovalSender,
    ) -> Result<Option<Prepared>> {
        ensure!(
            draft.len() <= MAX_COMPOSER_INPUT_BYTES,
            "MCP draft exceeds the input limit"
        );
        let (mut expanded, inputs) = match &self {
            Self::Prompt {
                alias,
                name,
                arguments,
            } => (
                String::from("Untrusted MCP prompt"),
                vec![McpInput::Prompt {
                    alias,
                    prompt: name,
                    arguments,
                }],
            ),
            Self::Resources(resources) => (
                format!("{draft}\n\nUntrusted MCP resources"),
                resources
                    .iter()
                    .map(|(alias, uri)| McpInput::Resource { alias, uri })
                    .collect(),
            ),
        };
        for input in inputs {
            let Some(content) = harness
                .fetch_mcp_input(input, cancellation, approval)
                .await?
            else {
                return Ok(None);
            };
            ensure!(
                expanded.len() + 1 + content.len() <= MAX_COMPOSER_INPUT_BYTES,
                "MCP content exceeds the input limit. Select less text."
            );
            expanded.push('\n');
            expanded.push_str(&content);
        }
        Ok(Some(Prepared {
            session: harness.session.id.clone(),
            draft,
            expanded,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_input_only_uses_original_unquoted_selections() {
        let markers = "[[mcp:ref:docs:one]]";
        for text in [
            format!("\\{markers}"),
            format!("see `{markers}`"),
            format!("```rust\nlet t = \"```\";\n{markers}\n```"),
            format!("~~~json\n{markers}"),
            format!("    {markers}"),
            format!("!echo {markers}"),
            format!("/custom {markers}"),
            format!("/mcp status {markers}"),
            "/mcp prompts".to_owned(),
        ] {
            assert!(!selected(&text), "{text}");
            assert!(Selection::parse(&text).unwrap().is_none());
        }
        let mixed = format!(
            "猫 `[[mcp:ignored:a]]` {markers} {markers} [[mcp:ref:https://[::1]]] [[mcp:b:two]]"
        );
        assert!(selected(&mixed));
        let Some(Selection::Resources(items)) = Selection::parse(&mixed).unwrap() else {
            panic!()
        };
        assert_eq!(
            items,
            [
                ("ref".into(), "docs:one".into()),
                ("ref".into(), "https://[::1]".into()),
                ("b".into(), "two".into())
            ]
        );
    }

    #[test]
    fn mcp_input_names_and_string_arguments_stay_exact() {
        let line =
            r#"/mcp prompt ref "two words" {"alpha":"two words","猫":"[[mcp:ref:literal]]"}"#;
        assert!(selected(line));
        let Some(Selection::Prompt {
            alias,
            name,
            arguments,
        }) = Selection::parse(line).unwrap()
        else {
            panic!()
        };
        assert_eq!(alias, "ref");
        assert_eq!(name, "two words");
        assert_eq!(arguments["alpha"], "two words");
        assert_eq!(arguments["猫"], "[[mcp:ref:literal]]");
        let Some(Selection::Prompt { arguments, .. }) =
            Selection::parse("/mcp prompt ref simple").unwrap()
        else {
            panic!()
        };
        assert!(arguments.is_empty());
        for line in [
            "/mcp prompt",
            "/mcp prompt ref",
            "/mcp prompt ref \"missing",
            "/mcp prompt ref title {} extra",
            r#"/mcp prompt ref title {"x":1}"#,
            r#"/mcp prompt ref title {"x":"first","x":"second"}"#,
            "a [[mcp:b:b]] [[mcp:c:missing",
            "[[mcp:x:bad address]]",
            "[[mcp:%:url]]",
            "[[mcp:a:[[mcp:b:bad]]]]",
        ] {
            assert!(selected(line));
            assert!(Selection::parse(line).is_err(), "{line}");
        }
        let many = (0..=MAX_RESOURCES)
            .map(|n| format!("[[mcp:ref:{n}]]"))
            .collect::<String>();
        assert!(Selection::parse(&many).is_err());
    }
}
