# Proposal

## Why

Updating the setup action changed text copied into the auto-install incident fixture. The test failed to apply its mutation before it could check the existing workflow policy.

## What Changes

In `packages/kuru-delivery/tests/repo_validation.rs`, inject the script override at the bundle job and identify the affected native step by an explicit name. Keep explicit assertions for all four erroneous scopes.

## Impact

Test-only fixture maintenance in the delivery package. No change to pins, production validation, CI tasks or expected workflow behavior.
