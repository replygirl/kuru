# Proposal

## Why

The Windows held-descendant success fixture exhausted 95 retries in PR run
51365101908 while its Tokio clock was paused. Auto-advancing each sleep can
spend the recovery window before the filesystem has had that time to recover.

## What Changes

In `packages/kuru-memory/src/provision/native_tests.rs`, keep the clock
paused during setup of the first verified refusal and restore real pacing
when the test releases its only deliberate blocker. Keep the lock, identity,
payload and persistent-refusal checks intact.

## Impact

The Windows success path waits at least one real production retry interval.
There is no change to runtime retry budgets, cleanup, or test selection.
