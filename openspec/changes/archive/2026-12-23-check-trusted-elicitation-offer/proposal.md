# Proposal

## Why

The trusted stdio test compares a peer's captured initialize request to the original roots-only offer. The negotiated revision now also advertises form and link elicitation.

## What Changes

- Update the complete expected capability object in `apps/kuru-tui/tests/trust.rs`, preserving the four exact conversations and the privacy assertions.

## Impact

One existing Unix integration test, with no additional calls or protocol changes.
