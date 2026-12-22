# Proposal

## Why

Two native tests still search for the old generic wording when a project has a newer schema. This hides the stronger typed error contract and fails the coverage partition even when the expected refusal was returned.

## What Changes

Check the project discriminator, observed schema and compiled supported schema in the durable reopen and error cleanup fixtures. Preserve existing assertions about read-only memory and owned server cleanup.

## Impact

Only tests in `packages/kuru-memory/src/store.rs` and `packages/kuru-memory/src/store/open_error_reap_tests.rs` change. No production behavior or version numbers change.
