# Proposal

## Why

The personal-memory visibility test exhausted a native Windows x64 test thread's stack while exercising two projects, a change of recipient and reviewed dreams.

## What Changes

- Separate phases in `packages/kuru-runtime/src/mode_visibility_tests/personal.rs` so the test keeps fewer large values on its active stack while checking the same private routing, revocation, dream and cleanup behavior.

## Impact

Only the runtime test fixture changes. Keep the test inventory, isolated managed stores, deadlines and default thread stack unchanged.
