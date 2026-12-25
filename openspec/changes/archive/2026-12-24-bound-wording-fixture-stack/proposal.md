# Proposal

## Why

The wording adoption test exhausts the default debug test stack when several session constructions share one large async frame. This prevents it from checking the historical and resumed views on the same store.

## What Changes

Split the independent setup and final catalog repair phases in `packages/kuru-runtime/src/mode_memory_tests/wording.rs` into separately polled helpers. Preserve all assertions, sessions, checked opens and shutdown.

## Impact

One existing real-memory fixture. No production code, stack override, test exclusion or additional service launch.
