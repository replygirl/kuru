# Proposal

## Why

The macOS platform test reached the injected reader failure while its helper's marker existed but contained no PID yet. Waiting for file creation alone can miss readiness before the reaping assertion.

## What Changes

- Require the newline-terminated, valid PID in the reader-failure fixture in `packages/kuru-platform/src/unix/snapshot.rs`. Retain the existing bound and the native post-cleanup check.

## Impact

One Unix test fixture, with no change to the shipping observer or CI thresholds.
