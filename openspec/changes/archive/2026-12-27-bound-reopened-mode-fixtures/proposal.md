# Proposal

## Why

Windows x64 job 161333292638 overflowed the default test thread in the previous IFS session case. Its shared reopen fixture keeps two generations of setup, turns, replay and mode changes in one async body.

## What Changes

- Separate the setup and replay work in the built-in mode tests in `packages/kuru-runtime/src/tests/builtins.rs`. Keep the four callers' existing scenarios, assertions, cleanup and waits.

## Impact

Only test stack use changes. Preserve the default stack, unoptimized runtime profile, real isolated Dolt coverage and existing CI jobs.
