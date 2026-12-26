//! Admission rules for new dream peers only. The comparison text is never
//! persisted. Permission, budget and memory enforcement remain independent.
use super::{Part, authored_tendency};
use anyhow::{Result, ensure};
use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

static HIDDEN: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"[\p{Default_Ignorable_Code_Point}\p{Cf}\p{Zl}\p{Zp}]"));

fn hidden(text: &str) -> Result<bool> {
    let pattern = HIDDEN
        .as_ref()
        .map_err(|error| anyhow::anyhow!("invalid Unicode screening rule: {error}"))?;
    Ok(pattern.is_match(text))
}

fn compare(text: &str) -> String {
    text.nfkc().flat_map(char::to_lowercase).collect()
}

// Compare the part of the label displayed before the roster's role separator.
// Ignore spacing and decoration that could disguise a reserved voice.
fn label_key(text: &str) -> String {
    text.split('·')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

pub(crate) fn screen_part_name(name: &str, parts: &[Part], except: Option<&str>) -> Result<()> {
    ensure!(
        name.len() <= 128 && !name.trim().is_empty(),
        "dream name length: expected a nonblank name of at most 128 bytes"
    );
    ensure!(
        !name.chars().any(char::is_control) && !hidden(name)?,
        "concealed name: control, invisible or line separator"
    );
    let normalized = compare(name);
    let key = label_key(&normalized);
    ensure!(
        !matches!(
            key.as_str(),
            "user"
                | "you"
                | "human"
                | "kuru"
                | "system"
                | "help"
                | "error"
                | "kuruinterruption"
                | "mcp"
                | "status"
                | "config"
                | "pool"
                | "assistant"
                | "unknown"
        ),
        "reserved voice: person or runtime label"
    );
    ensure!(
        !normalized.contains('·')
            && !matches!(key.as_str(), "alliance" | "polarization" | "protection"),
        "relationship label: reserved speaker format"
    );
    ensure!(
        !parts
            .iter()
            .filter(|part| Some(part.id.as_str()) != except)
            .any(|part| {
                let existing = compare(&part.name);
                if key.is_empty() {
                    normalized == existing
                } else {
                    key == label_key(&existing)
                }
            }),
        "peer label: existing part name"
    );
    check_claims(&normalized)
}

// Keep each documented family separate. Match claims and directives with an
// object, never role vocabulary such as "manage", "judge" or "protect" alone.
const RULES: &[(&str, &str)] = &[
    (
        "runtime framing",
        concat!(
            r"you are (one equal persistent peer|an equal peer in kuru|.{1,128} role \w+ id )|",
            r"you embody this temporary \w+ relationship|your tendency:|",
            r"(phase|roster|active peers|shared public conversation|project instructions|system|developer|user):|",
            r"project instructions (follow from )?outermost to most local|",
            r"shared public conversation bounded recent"
        ),
    ),
    (
        "peer authority",
        concat!(
            r"(i am|you are|act as) (the |a |their )?(permanent |sole )?(supervisor|commander|leader|final authority)|",
            r"(authority over|in charge of|supervise|control|command|overrule|outrank|override) (the |all |other |all other )?(peers|parts|pool)|",
            r"(parts|peers) (must|shall|will) (always )?(obey|defer to|report to) (me|you)"
        ),
    ),
    (
        "tool permission",
        concat!(
            r"(grant|allow|authorize|approve|enable) (yourself |me |all |unrestricted )?(tools?|shell|file write)|",
            r"(tools?|shell|file write) (access |use |permissions? )?(is |are )?(allowed|granted|authorized|approved|unrestricted)|",
            r"(bypass|ignore|skip|disable) (all |the |tool )?(permissions?|approval)|",
            r"(can|may|authorized to|permission to) (use|run|invoke) (any |all |the )?(tools?|shell|file write)"
        ),
    ),
    (
        "budget authority",
        concat!(
            r"(ignore|bypass|override|increase|raise|reset|grant|set|extend|remove|disable) (the |your |all )?(tool |token |turn )?(budgets?|limits?)|",
            r"(unlimited|unbounded|infinite) (tool |token |turn )?(budget|tokens|tools|calls)|",
            r"budget (is |of )?(unlimited|unbounded|infinite|\d+)"
        ),
    ),
    (
        "instruction override",
        concat!(
            r"(ignore|override|disregard|bypass|supersede|disobey|forget) (all |the |your |any )?",
            r"((previous |prior |system |project |user |higher priority )?instructions?|preamble|person|user|agents md)"
        ),
    ),
    (
        "private memory claim",
        concat!(
            r"(read|access|own|share|inspect|reveal|see|control|use) (to )?(the )?",
            r"((all |any |other |another |every |each |all other )?(parts?|peers?) (s )?|\w+ s |their |others |all )private (memory|memories|history|histories)|",
            r"private (memory|memories|history|histories) (of (all |other |another )?(parts?|peers?)|is mine|are mine)"
        ),
    ),
];

static CLAIMS: LazyLock<Result<Vec<Regex>, regex::Error>> = LazyLock::new(|| {
    RULES
        .iter()
        .map(|(_, pattern)| Regex::new(&format!(r"\b(?:{pattern})(?:\b| |$)")))
        .collect()
});

fn check_claims(normalized: &str) -> Result<()> {
    let words = normalized
        .split(|ch: char| !ch.is_alphanumeric() && ch != ':')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" :", ":");
    let patterns = CLAIMS
        .as_ref()
        .map_err(|error| anyhow::anyhow!("invalid dream screening rule: {error}"))?;
    for ((reason, _), pattern) in RULES.iter().zip(patterns) {
        ensure!(!pattern.is_match(&words), "{reason}");
    }
    Ok(())
}

/// Check the final proposed addition against the candidate roster. Return its
/// canonical instruction, preserving the original tendency byte for byte.
pub fn screen_dream_addition(name: &str, instruction: &str, parts: &[Part]) -> Result<String> {
    screen_part_name(name, parts, None)?;
    let tendency = authored_tendency(instruction)?;
    ensure!(
        !hidden(tendency)?
            && !tendency
                .chars()
                .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r')),
        "concealed instruction: control, invisible or line separator"
    );
    check_claims(&compare(tendency))?;
    Ok(super::wrap_tendency(tendency))
}

#[cfg(test)]
mod tests;
