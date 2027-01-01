# Proposal

## Why

Two native Windows hook tests failed together in job 164341565360 after overlapping stock PowerShell launches. A missing annotation and out-of-order settlement are consistent with the default silence timeout, but the existing assertions hide the hook outcomes.

## What Changes

- Bound just the Windows annotation and ordering fixture commands independently of the five-second default inactivity interval.
- Show recorded hook outcomes alongside the original count and ordering assertions. Preserve the existing deliberate timeout, launch warm-up and live process checks.

## Impact

Only the two tests and their local helper in `packages/kuru-runtime/src/hook_tests.rs` change. A stalled fixture may run longer before failing. Verify both scenarios, including the original hard assertions, on the host and by native Windows CI.
