# Proposal

## Why

The Ubuntu instrumented terminal test on PR #573 saw a different revision after cancelling dream review. The first frame appears before the project records its first-run memory notice, so a reader can capture the baseline too early.

## What Changes

- Wait for the existing draft to appear before the decision fixture in `apps/kuru-tui/tests/support/dreams.rs` reads the initial revision. Kuru admits input after recording the notice.
- Keep all assertions on the live revision, membership, candidate and notes across cancellation, rejection, acceptance and undo.

## Impact

The native terminal tests wait for one completed composer frame. No production or workflow changes.
