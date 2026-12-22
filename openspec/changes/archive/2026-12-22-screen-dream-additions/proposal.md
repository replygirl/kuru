# Proposal

## Why

A dream can turn arbitrary model text into a persistent peer name and instruction. Today a peer called `user` can even look like the person in the transcript. The runtime needs deterministic checks on new proposals and an independent way to display existing identities.

## What Changes

- Screen each final dream addition for impersonation, concealed text, copied runtime framing and explicit claims of authority or private access. Preserve the equal-peer constructor and reject only the offending proposal.
- Identify replies, person messages and notices by origin in the terminal, including stored transcripts.
- Document the rules and their limits. No existing identity or history changes.

## Capabilities

### New Capabilities

### Modified Capabilities

- `peer-cognition` gains content checks before dream promotion.
- `chat-harness` distinguishes transcript authors independently of display names.

## Impact

Core owns the checks and uses pinned Unicode normalization and pattern matching already present in the dependency graph. Runtime owns proposal order and reporting. The terminal and its tests consume stored author information. No migration, new setting or model call is needed.

## Surfaces

- [x] interactive — transcript identity and dream reports
- [ ] deploy
- [ ] integration
- [x] agent-behavior — newly proposed peer tendencies
