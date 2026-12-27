# Proposal

## Why

The Windows run for PR #497 displayed the correct nested instruction source, but the test expected the Unix path separator. It also counted two BEL terminators from console title sequences as audible notifications.

## What Changes

- Match the nested source with the host's separator and share the terminal event parser across the plain and full-screen notification fixtures. Keep the exact counts, grant choices and completed-frame checks.

## Impact

Only `apps/kuru-tui/tests/support/plain.rs` and `apps/kuru-tui/tests/support/notifications.rs` change. The original authorization and notification semantics remain intact.
