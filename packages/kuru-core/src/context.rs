//! Non-content measurements for an estimated per-request context fit.
//!
//! Estimates are deliberately labelled: a local tokenizer does not know the
//! provider's full envelope, and bytes are not an upper bound on provider
//! tokens. Serialized transport limits remain a separate connector check.

use std::fmt;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::Sourced;

pub const DEFAULT_OUTPUT_RESERVE_TOKENS: u64 = 8_192;
pub const MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS: u64 = 2_000_000;
pub const DEFAULT_COMPACTION_THRESHOLD_PERCENT: u8 = 75;
pub const DEFAULT_COMPACTION_OUTPUT_RESERVE_TOKENS: u64 = 1_024;

/// Local policy for deciding whether one ordinary request should first compact
/// its actor-private context. It grants no visibility or provider authority.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ContextCompactionPolicy {
    pub threshold_percent: u8,
    pub output_reserve_tokens: u64,
}

impl Default for ContextCompactionPolicy {
    fn default() -> Self {
        Self {
            threshold_percent: DEFAULT_COMPACTION_THRESHOLD_PERCENT,
            output_reserve_tokens: DEFAULT_COMPACTION_OUTPUT_RESERVE_TOKENS,
        }
    }
}

impl ContextCompactionPolicy {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (50..=95).contains(&self.threshold_percent),
            "context compaction threshold must be between 50 and 95 percent"
        );
        ensure!(
            (1..=MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS).contains(&self.output_reserve_tokens),
            "context compaction output reserve must be between 1 and 2000000 tokens"
        );
        Ok(())
    }

    /// Compare the full pre-omission ordinary request, including its ordinary
    /// output reserve, with the selected effective model window.
    pub fn threshold_reached(&self, estimate: &ContextEstimate) -> Result<bool> {
        self.validate()?;
        estimate.budget.validate()?;
        let occupied = estimate
            .estimated_input_tokens
            .saturating_add(estimate.budget.output_reserve_tokens);
        let threshold = estimate
            .budget
            .window
            .value
            .saturating_mul(u64::from(self.threshold_percent))
            .saturating_add(99)
            / 100;
        Ok(occupied >= threshold)
    }

    /// Resolve the compaction request's independent output reserve against the
    /// same effective model window, refusing before inference when it cannot fit.
    pub fn request_budget(&self, window: Sourced<u64>) -> Result<ContextBudget> {
        self.validate()?;
        ensure!(
            self.output_reserve_tokens <= window.value,
            "context compaction output reserve exceeds the effective model window"
        );
        ContextBudget::resolve(window, None, Some(self.output_reserve_tokens))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ContextBudget {
    pub window: Sourced<u64>,
    pub output_reserve_tokens: u64,
}

impl ContextBudget {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.window.value > 0, "context window must be positive");
        ensure!(
            (1..=MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS).contains(&self.output_reserve_tokens),
            "context output reserve must be between 1 and 2000000 tokens"
        );
        Ok(())
    }

    /// Direct callers without an explicit runtime budget still receive a
    /// documented assumed window; they never bypass native preflight.
    pub fn legacy_default() -> Self {
        let window = Sourced::built_in(128_000);
        Self {
            output_reserve_tokens: Self::default_reserve(window.value, None),
            window,
        }
    }

    fn default_reserve(window: u64, model_max_output_tokens: Option<u64>) -> u64 {
        DEFAULT_OUTPUT_RESERVE_TOKENS
            .min(
                model_max_output_tokens
                    .filter(|value| *value > 0)
                    .unwrap_or(u64::MAX),
            )
            .min((window / 4).max(1))
    }

    /// Reserve at most a quarter of a tiny window by default. Provider output
    /// metadata narrows this reserve; it does not become a new wire parameter.
    pub fn resolve(
        window: Sourced<u64>,
        model_max_output_tokens: Option<u64>,
        configured_reserve_tokens: Option<u64>,
    ) -> Result<Self> {
        ensure!(window.value > 0, "context window must be positive");
        let default = Self::default_reserve(window.value, model_max_output_tokens);
        let output_reserve_tokens = configured_reserve_tokens.unwrap_or(default);
        ensure!(
            (1..=MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS).contains(&output_reserve_tokens),
            "context output reserve must be between 1 and 2000000 tokens"
        );
        let budget = Self {
            window,
            output_reserve_tokens,
        };
        budget.validate()?;
        Ok(budget)
    }

    pub fn check_fit(
        &self,
        estimated_input_tokens: u64,
        native_continuation_mandatory: bool,
    ) -> std::result::Result<(), ContextTooLarge> {
        if estimated_input_tokens
            .checked_add(self.output_reserve_tokens)
            .is_some_and(|total| total <= self.window.value)
        {
            Ok(())
        } else {
            Err(ContextTooLarge {
                estimated_input_tokens,
                output_reserve_tokens: self.output_reserve_tokens,
                window_tokens: self.window.value,
                native_continuation_mandatory,
            })
        }
    }
}

/// Fixed categories only: no prompt text, actor names or native continuation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ContextSourceKind {
    Instructions,
    /// Connector-level aggregate; runtime classifies embedded optional rows.
    SelectedInstructions,
    ToolSchemas,
    PublicTranscript,
    PrivateHistory,
    ContextSummary,
    Notes,
    /// Connector-level aggregate; runtime classifies its constituent rows.
    SelectedInput,
    /// Base64 image URLs excluded from text tokenization.
    ImageInput,
    CurrentInput,
    RequiredReceipts,
    NativeContinuation,
    WireOverhead,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ContextSourceSize {
    pub kind: ContextSourceKind,
    pub serialized_bytes: u64,
    pub estimated_tokens: u64,
    pub units: u64,
    pub mandatory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ContextEstimate {
    pub budget: ContextBudget,
    pub final_body_bytes: u64,
    pub estimated_input_tokens: u64,
    #[serde(default)]
    pub sizing: ContextSizing,
    /// Native pending input/output and matching receipts cannot be sliced to
    /// make this request fit.
    pub native_continuation_mandatory: bool,
    pub sources: Vec<ContextSourceSize>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContextSizing {
    #[default]
    LegacyByteEstimate,
    ConservativeByteFallback,
    O200kBaseEstimate,
    MixedNativeEstimate,
}

impl ContextSizing {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LegacyByteEstimate => "byte estimate",
            Self::ConservativeByteFallback => "byte fallback",
            Self::O200kBaseEstimate => "o200k estimate",
            Self::MixedNativeEstimate => "mixed native estimate",
        }
    }
}

impl ContextEstimate {
    /// A deliberately conservative *estimate* from final serialized request
    /// bytes. Punctuation-rich inputs may still tokenize more densely.
    pub fn for_final_body(
        budget: ContextBudget,
        final_body_bytes: u64,
        native_continuation_mandatory: bool,
        sources: Vec<ContextSourceSize>,
    ) -> Self {
        Self {
            budget,
            final_body_bytes,
            estimated_input_tokens: estimated_tokens_for_bytes(final_body_bytes),
            sizing: ContextSizing::LegacyByteEstimate,
            native_continuation_mandatory,
            sources,
        }
    }

    pub fn from_measured_final_body(
        budget: ContextBudget,
        final_body_bytes: u64,
        estimated_input_tokens: u64,
        sizing: ContextSizing,
        native_continuation_mandatory: bool,
        sources: Vec<ContextSourceSize>,
    ) -> Self {
        Self {
            budget,
            final_body_bytes,
            estimated_input_tokens,
            sizing,
            native_continuation_mandatory,
            sources,
        }
    }

    pub fn ensure_fits(&self) -> std::result::Result<(), ContextTooLarge> {
        self.budget.check_fit(
            self.estimated_input_tokens,
            self.native_continuation_mandatory,
        )
    }
}

pub const fn estimated_tokens_for_bytes(bytes: u64) -> u64 {
    bytes / 2 + bytes % 2
}

/// Fixed text keeps private request content out of diagnostics and journals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextTooLarge {
    pub estimated_input_tokens: u64,
    pub output_reserve_tokens: u64,
    pub window_tokens: u64,
    pub native_continuation_mandatory: bool,
}

impl fmt::Display for ContextTooLarge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "estimated provider request exceeds context window before dispatch (input estimate {}, output reserve {}, window {} tokens)",
            self.estimated_input_tokens, self.output_reserve_tokens, self.window_tokens
        )
    }
}

impl std::error::Error for ContextTooLarge {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_window_reserve_is_bounded_and_failure_is_typed() {
        let budget =
            ContextBudget::resolve(Sourced::configured_assumption(120), Some(80), None).unwrap();
        assert_eq!(budget.output_reserve_tokens, 30);
        assert!(budget.check_fit(90, false).is_ok());
        assert_eq!(budget.check_fit(91, false).unwrap_err().window_tokens, 120);
        let configured =
            ContextBudget::resolve(Sourced::configured_assumption(120), None, Some(121)).unwrap();
        assert!(configured.check_fit(0, false).is_err());
        assert!(
            ContextBudget {
                window: Sourced::configured_assumption(0),
                output_reserve_tokens: 1,
            }
            .validate()
            .is_err()
        );
        assert!(
            ContextBudget {
                window: Sourced::configured_assumption(120),
                output_reserve_tokens: 0,
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn byte_derived_estimate_is_labelled_and_keeps_no_request_content() {
        let budget = ContextBudget::resolve(Sourced::built_in(128_000), None, None).unwrap();
        let estimate = ContextEstimate::for_final_body(budget, 9, false, vec![]);
        assert_eq!(estimate.estimated_input_tokens, 5);
        assert!(estimate.ensure_fits().is_ok());
    }

    #[test]
    fn compaction_policy_uses_full_reserved_request_and_refuses_impossible_reserve() {
        let policy = ContextCompactionPolicy::default();
        let budget = ContextBudget::resolve(Sourced::built_in(1_000), None, Some(100)).unwrap();
        let below = ContextEstimate::from_measured_final_body(
            budget.clone(),
            1,
            649,
            ContextSizing::ConservativeByteFallback,
            false,
            vec![],
        );
        let exact = ContextEstimate::from_measured_final_body(
            budget,
            1,
            650,
            ContextSizing::ConservativeByteFallback,
            false,
            vec![],
        );
        assert!(!policy.threshold_reached(&below).unwrap());
        assert!(policy.threshold_reached(&exact).unwrap());
        assert_eq!(
            policy
                .request_budget(Sourced::built_in(2_000))
                .unwrap()
                .output_reserve_tokens,
            1_024
        );
        assert!(policy.request_budget(Sourced::built_in(1_000)).is_err());
        for threshold_percent in [49, 96] {
            assert!(
                ContextCompactionPolicy {
                    threshold_percent,
                    ..policy
                }
                .validate()
                .is_err()
            );
        }
    }
}
