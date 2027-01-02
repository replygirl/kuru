# Proposal

## Why

Mise released 2027.1.1 after the toolchain refresh merged. Keep automation on the current patch with a locally verified binary.

## What Changes

- Move the root recommendation and every workflow installation to 2027.1.1.
- Match the published Windows verifier, launch budgets, repository checks and contributor documentation to the workflow version.
- Preserve terminal access for developer commands that read keystrokes through mise's new Unix output mode.

## Impact

The source-build minimum stays fixed. The existing lockfiles must still resolve exactly on the new runner. No application or publication policy changes.

## Surfaces

- [x] interactive — preserve keyboard and terminal access for local tasks
- [x] deploy — workflow tool installation
- [x] integration — exact mise version and release receipt
- [ ] agent-behavior — no model or tool policy changes
