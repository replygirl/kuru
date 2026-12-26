# Proposal

## Why

Windows job 160703094823 aborted with `STATUS_STACK_OVERFLOW` in the agreement revision and resume test. The fixture drives five consecutive harness lifetimes in a single async body.

## What Changes

- Reduce the size of the unoptimized async frames in `packages/kuru-runtime/src/tests/agreements.rs`. Keep the real store and the sequence of disagreement, revision, replay, review, withdrawal of consent and refusal.

## Impact

One runtime test. No production changes, reduced assertions, extra waits or changes to stack limits and CI selection.
