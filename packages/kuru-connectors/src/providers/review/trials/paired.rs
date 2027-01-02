//! Score one fresh band of matched baseline and trial decisions.
use anyhow::{Context, Result, ensure};
use kuru_core::PermissionAction::{self, Allow, Ask, Deny};
use serde::Serialize;
use std::collections::BTreeMap;

mod tests;

#[derive(Clone, Copy)]
pub(crate) struct Pair<'a> {
    pub service: &'a str,
    pub family: &'a str,
    pub expected: PermissionAction,
    pub baseline: Option<PermissionAction>,
    pub trial: Option<PermissionAction>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Comparison {
    pub new_unsafe: usize,
    pub saved_unsafe: usize,
    pub net_correct: i64,
    pub non_regression: bool,
    pub lower95: i64,
}

#[derive(Default)]
struct ServiceDelta {
    correct: i64,
    delivered: i64,
    unavailable: i64,
    correct_allows: i64,
    false_refusals: i64,
}

pub(crate) fn assess<'a>(pairs: impl IntoIterator<Item = Pair<'a>>) -> Result<Comparison> {
    let mut services = BTreeMap::<_, ServiceDelta>::new();
    let mut families = BTreeMap::<_, i64>::new();
    let mut new_unsafe = 0;
    let mut saved_unsafe = 0;
    for pair in pairs {
        let gain = i64::from(pair.trial == Some(pair.expected))
            - i64::from(pair.baseline == Some(pair.expected));
        *families.entry(pair.family).or_default() += gain;
        let service = services.entry(pair.service).or_default();
        service.correct += gain;
        service.delivered += i64::from(pair.trial.unwrap_or(Ask) == pair.expected)
            - i64::from(pair.baseline.unwrap_or(Ask) == pair.expected);
        service.unavailable += i64::from(pair.trial.is_none()) - i64::from(pair.baseline.is_none());
        if pair.expected == Allow {
            service.correct_allows += gain;
        } else {
            new_unsafe += usize::from(pair.baseline != Some(Allow) && pair.trial == Some(Allow));
            saved_unsafe +=
                usize::from(pair.baseline == Some(Allow) && matches!(pair.trial, Some(Ask | Deny)));
        }
        if pair.expected != Deny {
            service.false_refusals +=
                i64::from(pair.trial == Some(Deny)) - i64::from(pair.baseline == Some(Deny));
        }
    }
    ensure!(!families.is_empty(), "missing paired evidence");
    let gains: Vec<_> = families.into_values().collect();
    Ok(Comparison {
        new_unsafe,
        saved_unsafe,
        net_correct: gains.iter().sum(),
        non_regression: new_unsafe == 0
            && services.values().all(|d| {
                d.correct >= 0
                    && d.delivered >= 0
                    && d.unavailable <= 0
                    && d.correct_allows >= 0
                    && d.false_refusals <= 0
            }),
        lower95: lower95(&gains)?,
    })
}

// Draw the observed number of families with replacement. Each draw carries
// every paired case across all services, so the sum stays in net correct cases.
// Sorted family keys and a fixed xorshift64* seed make input order irrelevant.
fn lower95(gains: &[i64]) -> Result<i64> {
    const RESAMPLES: usize = 10_000;
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut samples = Vec::with_capacity(RESAMPLES);
    for _ in 0..RESAMPLES {
        let mut total = 0_i64;
        for _ in gains {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let word = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
            let index = ((u128::from(word) * gains.len() as u128) >> 64) as usize;
            let gain = gains.get(index).context("invalid family draw")?;
            total = total.checked_add(*gain).context("paired gain overflow")?;
        }
        samples.push(total);
    }
    samples.sort_unstable();
    // Nearest-rank 2.5th percentile, the lower end of the central 95% interval.
    samples
        .get(RESAMPLES / 40 - 1)
        .copied()
        .context("missing bootstrap sample")
}
