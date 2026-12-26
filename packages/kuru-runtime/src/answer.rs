//! A caller's optional contract for the final public answer of a local run.
//! Compilation is offline. Neither schema contents nor rejected replies are
//! copied into the public transcript, diagnostics or retry identity.
use anyhow::{Context, Result, ensure};
use jsonschema::{PatternOptions, Retrieve, Uri, Validator};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;

pub const MAX_ANSWER_SCHEMA_BYTES: usize = 64 * 1024;

pub struct AnswerSchema {
    pub(crate) document: Arc<Value>,
    validator: Validator,
    pub(crate) digest: String,
}

impl std::fmt::Debug for AnswerSchema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnswerSchema").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerVerdict {
    Matched,
    Missing,
    InvalidJson,
    Mismatch,
}

impl AnswerVerdict {
    pub fn failure(self) -> Option<&'static str> {
        match self {
            Self::Matched => None,
            Self::Missing => Some("the model returned no answer"),
            Self::InvalidJson => Some("the answer is not a single JSON value"),
            Self::Mismatch => Some("the answer does not match the output schema"),
        }
    }
}

struct Offline;

impl Retrieve for Offline {
    fn retrieve(&self, _: &Uri<String>) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Err("external schema references are disabled".into())
    }
}

// Also catch references inside unselected definitions, which may never
// reach the retriever. Literal data and property names are not keywords.
fn check_document(value: &Value, depth: usize) -> Result<()> {
    ensure!(depth <= 32, "output schema nesting exceeds 32 levels");
    match value {
        Value::Object(entries) => {
            for (key, child) in entries {
                match key.as_str() {
                    "$ref" | "$dynamicRef" | "$recursiveRef" => ensure!(
                        child
                            .as_str()
                            .is_some_and(|uri| uri.is_empty() || uri.starts_with('#')),
                        "only local references are allowed in an output schema"
                    ),
                    "properties" | "patternProperties" | "$defs" | "definitions"
                    | "dependentSchemas" | "dependencies" => {
                        if let Some(map) = child.as_object() {
                            for schema in map.values() {
                                check_document(schema, depth + 1)?;
                            }
                        }
                    }
                    "enum" | "const" | "default" | "examples" => {}
                    _ => check_document(child, depth + 1)?,
                }
            }
        }
        Value::Array(values) => {
            for child in values {
                check_document(child, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl AnswerSchema {
    pub fn compile(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_ANSWER_SCHEMA_BYTES,
            "output schema exceeds {MAX_ANSWER_SCHEMA_BYTES} bytes"
        );
        let document: Value =
            serde_json::from_slice(bytes).context("invalid output schema JSON")?;
        check_document(&document, 0)?;
        let validator = jsonschema::options()
            .with_retriever(Offline)
            .with_pattern_options(
                PatternOptions::regex()
                    .size_limit(1024 * 1024)
                    .dfa_size_limit(1024 * 1024),
            )
            .build(&document)
            .map_err(|_| anyhow::anyhow!("invalid or unsupported offline JSON Schema"))?;
        let mut hash = Sha256::new();
        hash.update(b"kuru.output-schema.v1\0");
        hash.update(serde_json::to_vec(&document)?);
        Ok(Self {
            document: Arc::new(document),
            validator,
            digest: hash
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        })
    }

    pub fn verdict(&self, output: &crate::TurnOutput) -> AnswerVerdict {
        self.check(
            (output.response_outcome != Some(crate::ResponseOutcome::Empty))
                .then_some(output.text.as_str()),
        )
    }

    fn check(&self, text: Option<&str>) -> AnswerVerdict {
        self.inspect(text).0
    }

    /// Only this speaker receives the correction. Never put a validator's
    /// rendering of the rejected value into the next input or a diagnostic.
    pub(crate) fn correction(&self, text: Option<&str>) -> Option<String> {
        let (verdict, detail) = self.inspect(text);
        let reason = verdict.failure()?;
        Some(format!(
            "Correct your previous answer because {reason}{detail}. Return only a single JSON value satisfying the requested schema. Use the results already obtained. Do not call tools."
        ))
    }

    fn inspect(&self, text: Option<&str>) -> (AnswerVerdict, String) {
        let Some(answer) = text.filter(|s| !s.trim().is_empty()) else {
            return (AnswerVerdict::Missing, String::new());
        };
        let instance = match serde_json::from_str::<Value>(answer) {
            Ok(value) => value,
            Err(error) => {
                return (
                    AnswerVerdict::InvalidJson,
                    format!(" (line {}, column {})", error.line(), error.column()),
                );
            }
        };
        match self.validator.validate(&instance) {
            Ok(()) => (AnswerVerdict::Matched, String::new()),
            Err(error) => (
                AnswerVerdict::Mismatch,
                format!(" (failed {} check)", error.kind().keyword()),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_the_whole_answer_with_local_references() {
        let schema = AnswerSchema::compile(
            br##"{
            "$defs": {"answer": {"type":"integer","minimum":1}},
            "$ref":"#/$defs/answer"
        }"##,
        )
        .unwrap();
        assert_eq!(schema.check(None), AnswerVerdict::Missing);
        assert_eq!(schema.check(Some(" ")), AnswerVerdict::Missing);
        assert_eq!(schema.check(Some("1 {}")), AnswerVerdict::InvalidJson);
        assert_eq!(schema.check(Some("0")), AnswerVerdict::Mismatch);
        assert_eq!(schema.check(Some("1")), AnswerVerdict::Matched);
        assert!(schema.correction(Some("1")).is_none());
        let message = schema.correction(Some("-987654")).unwrap();
        assert!(message.contains("minimum") && !message.contains("987654"));
        assert!(schema.correction(Some("1 }")).unwrap().contains("column"));
        assert_eq!(
            schema.check(Some(&format!("1{}x", " ".repeat(65_536)))),
            AnswerVerdict::InvalidJson
        );
        for kind in [
            AnswerVerdict::Missing,
            AnswerVerdict::InvalidJson,
            AnswerVerdict::Mismatch,
        ] {
            assert!(kind.failure().is_some());
        }
        assert!(AnswerVerdict::Matched.failure().is_none());
    }

    #[test]
    fn limit_schemas_without_following_external_references() {
        for invalid in [
            r#"{"$ref":"file:///never-read"}"#,
            r#"{"properties":{"x":{"$recursiveRef":"part.json"}}}"#,
            r#"{"$defs":{"unused":{"$dynamicRef":"https://invalid.example"}}}"#,
            r##"{"$ref":"#/$defs/absent"}"##,
            r#"{"type":"not-a-type"}"#,
            r#"{"pattern":"("}"#,
            "not JSON",
        ] {
            assert!(
                AnswerSchema::compile(invalid.as_bytes()).is_err(),
                "{invalid}"
            );
        }
        let deep = format!("{}true{}", r#"{"allOf":["#.repeat(33), "]}".repeat(33));
        assert!(AnswerSchema::compile(deep.as_bytes()).is_err());
        let mut full = b"true".to_vec();
        full.resize(MAX_ANSWER_SCHEMA_BYTES, b' ');
        let schema = AnswerSchema::compile(&full).unwrap();
        assert_eq!(
            schema.digest,
            AnswerSchema::compile(b"true").unwrap().digest
        );
        assert!(schema.digest != AnswerSchema::compile(b"false").unwrap().digest);
        full.push(b' ');
        assert!(AnswerSchema::compile(&full).is_err());
        let literal = br#"{"properties":{"$ref":{"const":{"$ref":"literal"}}}}"#;
        let schema = AnswerSchema::compile(literal).unwrap();
        assert_eq!(
            schema.check(Some(r#"{"$ref":{"$ref":"literal"}}"#)),
            AnswerVerdict::Matched
        );
        assert!(!format!("{schema:?}").contains("literal"));
    }
}
