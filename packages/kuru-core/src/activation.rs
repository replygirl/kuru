//! Pure rules for a single facing decision. Only evidence established
//! during this turn can acquire a score, including an explicit zero.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Bound the optional recent evidence for a single participant.
pub const MAX_RECENT_REPORTS: u8 = 16;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivationPolicy {
    pub source: ActivationSource,
    pub history: Option<ActivationFade>,
    pub precedence: DirectionPriority,
    pub fallback: SilentChoice,
    pub passing: SpeakerPassing,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationSource {
    #[default]
    Report,
    /// Require a nonblank reason for every current state report.
    Bid,
    ReportOrDraft(f64),
    ReportWithRecent {
        window: u8,
        weight: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivationFade {
    /// Fraction of the next turn's score contributed by a previous value.
    pub weight: f64,
    /// Number of completed turns over which that weight falls linearly to zero.
    pub turns: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriorActivation {
    pub completed_turn: usize,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectionPriority {
    #[default]
    TargetThenFocus,
    FocusThenTarget,
    ActivationThenTargetThenFocus,
    TargetThenBids,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SilentChoice {
    #[default]
    AuthoredOrder,
    StableId,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerPassing {
    #[default]
    Fixed,
    AfterReport,
    BeforeText,
}

impl ActivationPolicy {
    pub fn validate(self) -> Result<()> {
        if let ActivationSource::ReportWithRecent { window, weight } = self.source {
            ensure!(
                (1..=MAX_RECENT_REPORTS).contains(&window) && weight > 0.0 && weight < 1.0,
                "recent reports need a bounded window and positive shares"
            );
        }
        if let ActivationSource::ReportOrDraft(level) = self.source {
            ensure!(
                (0.0..=1.0).contains(&level),
                "draft activation must be between zero and one"
            );
        }
        if let Some(fade) = self.history {
            ensure!(
                fade.weight > 0.0 && fade.weight < 1.0,
                "prior weight must leave positive current and prior shares"
            );
            ensure!(
                fade.turns > 0,
                "activation must fade over at least one completed turn"
            );
        }
        Ok(())
    }

    pub fn current(self, report: Option<f64>, drafted: bool) -> Option<f64> {
        report.or(match self.source {
            ActivationSource::ReportOrDraft(level) if drafted => Some(level),
            _ => None,
        })
    }

    /// Use only an observed current signal. Retain the raw level independently
    /// so past reports do not feed back into the next turn as new evidence.
    pub fn with_recent(self, current: f64, recent: &[f64]) -> f64 {
        match self.source {
            ActivationSource::ReportWithRecent { weight, .. } if !recent.is_empty() => {
                let mean = recent.iter().sum::<f64>() / recent.len() as f64;
                (1.0 - weight) * current + weight * mean
            }
            _ => current,
        }
    }

    pub fn prior_weight(self, prior: PriorActivation, completed: usize) -> f64 {
        let Some(fade) = self.history else { return 0.0 };
        let Some(age) = completed.checked_sub(prior.completed_turn) else {
            return 0.0;
        };
        if prior.completed_turn == 0
            || age >= fade.turns as usize
            || !(0.0..=1.0).contains(&prior.value)
        {
            return 0.0;
        }
        fade.weight * (1.0 - age as f64 / f64::from(fade.turns))
    }

    /// Store the raw current value separately so earlier influences are
    /// never amplified by being counted as fresh reports on later turns.
    pub fn score(self, current: f64, prior: Option<PriorActivation>, completed: usize) -> f64 {
        if let Some(previous) = prior {
            let weight = self.prior_weight(previous, completed);
            if weight > 0.0 {
                return (1.0 - weight) * current + weight * previous.value;
            }
        }
        current
    }
}

impl DirectionPriority {
    /// The caller has already filtered out expired and unavailable focus.
    pub fn applicable<'a>(
        self,
        target: Option<&'a str>,
        focus: Option<(&'a str, usize)>,
        scores: &BTreeMap<String, f64>,
    ) -> (Option<&'a str>, Option<(&'a str, usize)>) {
        match self {
            Self::ActivationThenTargetThenFocus if !scores.is_empty() => (None, None),
            Self::TargetThenBids if target.is_none() => {
                let tied = focus.filter(|(id, _)| {
                    let Some(score) = scores.get(*id) else {
                        return false;
                    };
                    scores.values().all(|other| other <= score)
                        && scores
                            .iter()
                            .any(|(other, value)| other.as_str() != *id && value == score)
                });
                (None, tied)
            }
            Self::FocusThenTarget if focus.is_some() => (None, focus),
            _ if target.is_some() => (target, None),
            _ => (None, focus),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weight_fades_from_the_last_actual_turn() {
        let mut policy = ActivationPolicy::default();
        assert_eq!(policy.current(None, true), None);
        policy.source = ActivationSource::ReportOrDraft(0.4);
        assert_eq!(policy.current(Some(0.0), true), Some(0.0));
        assert_eq!(policy.current(None, true), Some(0.4));
        assert_eq!(policy.current(None, false), None);
        let prior = PriorActivation {
            completed_turn: 2,
            value: 1.0,
        };
        assert_eq!(policy.score(0.0, Some(prior), 2), 0.0);
        policy.history = Some(ActivationFade {
            weight: 0.5,
            turns: 2,
        });
        assert_eq!(policy.score(0.0, Some(prior), 1), 0.0);
        assert_eq!(policy.score(0.0, Some(prior), 2), 0.5);
        assert_eq!(policy.score(0.0, Some(prior), 3), 0.25);
        assert_eq!(policy.score(0.0, Some(prior), 4), 0.0);
        assert_eq!(policy.score(0.0, None, 2), 0.0);
        policy.validate().unwrap();
        let encoded = serde_json::to_string(&policy).unwrap();
        assert_eq!(policy, serde_json::from_str(&encoded).unwrap());
    }

    #[test]
    fn a_prior_report_cannot_replace_the_current_signal() {
        for (weight, turns) in [(1.0, 2), (f64::NAN, 2), (0.0, 1), (0.3, 0)] {
            let policy = ActivationPolicy {
                history: Some(ActivationFade { weight, turns }),
                ..Default::default()
            };
            assert!(policy.validate().is_err());
        }
        assert!(
            ActivationPolicy {
                source: ActivationSource::ReportOrDraft(-0.1),
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
}
