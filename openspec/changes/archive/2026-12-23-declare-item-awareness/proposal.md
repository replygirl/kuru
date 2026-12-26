# Proposal

## Why

The latest sixteen private notes currently count alike whenever a unit can read its notes. A mode needs to choose whether and how a particular memory contributes, while leaving its text and the person's inspection rights intact. This implements the origin, standing, influence and state-dependent recall portion of P3-32.

## What Changes

- Accept checked `memory.items` declarations for owner-specific private note kinds, transitions and state matches. Preserve the existing default and all built-in behavior.
- Capture a typed origin alongside a new project note. Derive its effective standing and weight from declared rules, recorded conditions, active identities, inputs and development. Rank inside the current notes grant, ahead of prompt assembly.
- Record content-free decisions for the person and show provenance in the existing note reader. Retain ordinary edit markers, revisions and explicit forget.
- Exercise synthetic modes, captured requests, grant refusals, real Dolt, old data and terminal behavior. Carrying, inter-unit links and holds, typed episodes, search and personal-store routing remain separate changes.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` declares and validates item rules.
- `mode-visibility-memory` applies the rules inside the existing grant.
- `versioned-memory` preserves an optional item origin with its addressed note.
- `durable-notes-inspection` displays private item information to the person.

## Impact

Touches kuru-core, kuru-runtime, kuru-memory, the TUI and documentation. Upgrade project schema 11 to 12 with a nullable message field and advance the checked local service contract for typed writes and reads. Earlier committed views remain readable. No dependency, provider, CLI command, authority, built-in mode or release change.

## Surfaces

- [x] interactive — existing notes and person-facing events
- [ ] deploy
- [x] integration — versioned project storage and the local memory service
- [x] agent-behavior — typed note selection, visibility and effective context
