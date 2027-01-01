# Require genuinely unique file edit context

## Why

The native file editor counts disjoint occurrences. It accepts replacing `aa` in `aaa` even though two starting positions match. The tool description also omits how context participates in matching and what to do about overlaps. Recent live trials reported repeated edit errors without enough detail to attribute them to a single cause.

## What Changes

- Check the first and last match against the same captured source. Explain the exact match and how to recover from stale, ambiguous or overlapping hunks to callers without exposing source content.
- Exercise rejection before mutation, retry on an unchanged file, successful editing and observable tool receipts in all six offline profiles.
- Document the existing exact-context contract.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The verified-file-edits requirement already requires uniqueness. Update connector validation and tool descriptions, the runtime's offline repair test and protocol docs. Permissions, schema, checkpoint semantics, peer scheduling, paid inputs and grades stay unchanged.

## Surfaces

- [x] interactive — callers can see a more specific edit rejection
- [ ] deploy
- [ ] integration
- [x] agent-behavior — the file_edit description and recovery guidance
