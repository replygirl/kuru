# Proposal

## Why

A Rust test can check other Rust source as data without calling any edited symbol. A real cleanup-scope violation in a new fixture exposed this gap during local integration.

## What Changes

- Extend the delivery package's `pr-impact.awk` local pass to retain source-tree inspections along with direct matches.
- Cover this in Git tree fixtures and document the selection in `docs/development.md`.

## Impact

The existing native PR tasks include source inspections when filtering the changed owner. Empty and broad selections still run the package. No permissions, runners, secrets or required checks change.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

## Operational surface

The same proposed tree feeds the awk pass. Source path strings stay inside the parser. Removing the extra matches reverts the selection change.
