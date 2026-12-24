# Proposal

## Why

Looking up a changed note requires copying several hashes and sequence numbers between separate commands. The terminal can retain these selections privately while a person reviews the evidence and chooses changes.

## What Changes

- Turn the interactive `/memory-history` list into a bounded browser for main revisions and retained candidates. Preserve `/memory-history HASH` and the provider-free command line.
- Show changed rows by kind, owner and exact address. Open note and compaction origins at the selected cut and permit a complete project-note preview only against the displayed current main revision.
- Let the person review each choice, back out, or explicitly confirm and inspect the resulting receipt. Handle stale views, unavailable pages and unresolved work without guessing or exposing private evidence elsewhere.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `command-registry` covers navigation, private review and explicit confirmation through the existing history command.

## Impact

Updates the terminal command, private inspection panel, runtime operator entry points, isolated native and simulated-frame tests and user guide. Reuses the checked history and revert operations. No new storage, wire shape, dependency, prompt or tool.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
