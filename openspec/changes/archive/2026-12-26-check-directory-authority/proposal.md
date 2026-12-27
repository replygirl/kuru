# Proposal

## Why

The Windows x64 report missed the directory authority and recovery key paths entirely. A wrong choice of volume could bind a recovery operation to another object or forget a workspace decision on restart.

## What Changes

Exercise the platform file identity APIs with real retained sibling directories in `packages/kuru-platform/tests/filesystem.rs`. Compare keys across reopen and replacement, and simulate a volume change with the existing fixture helper.

## Impact

Small native filesystem tests. No additional CI jobs, device changes or runtime changes. The combined Windows platform report covered 9,793 of 10,312 lines before the tests, below the existing 95% gate.
