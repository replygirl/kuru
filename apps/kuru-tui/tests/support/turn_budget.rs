//! Shared test backstops for the integration and in-crate TUI fixtures.
//! A progressing application turn has no fixed elapsed-time limit.

use std::time::Duration;

/// Test-only allowance for cancellation and cleanup.
pub const TURN_SETTLEMENT: Duration = Duration::from_secs(35);

/// Existing fixture bound for one scripted turn including settlement.
pub const TURN_BUDGET: Duration = Duration::from_secs(600).saturating_add(TURN_SETTLEMENT);
