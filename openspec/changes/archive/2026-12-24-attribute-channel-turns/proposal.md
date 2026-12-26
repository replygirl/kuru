# Proposal

## Why

A person resuming a session needs to see which conversation supplied each channel prompt. A messaging adapter may receive the same event again after losing its reply, so the host also needs to distinguish that retry from a new turn before any work runs.

## What Changes

- Admit an identified channel submission through the same local control host and checked runtime as other turns. Bind one stable delivery to its exact source, input and result without treating message text as terminal commands.
- Retain channel and conversation alongside the public prompt in a versioned record. Carry them through interrupted and completed turns, forks, the terminal transcript and Markdown and JSONL export.
- Give this in-process client only one-request tool decisions. Exclude instruction approvals and lasting grants. Keep agent, ordinary terminal and existing external control requests separate.
- Leave platform connections, account pairing, project selection and the guest permission service to the next gateway changes. No public network or command-line entrypoint opens in this change.

## Capabilities

### New Capabilities

### Modified Capabilities

- `session-control` — an in-process channel handoff under restricted review authority.
- `session-lifecycle` — an immutable, displayable source on a channel turn.

## Impact

`kuru-memory` owns the new public record body and the private owner contract. `kuru-runtime` owns the control admission and journal identity. `kuru` displays the public source and exports it. No schema migration or new dependency. Earlier public records remain readable. An older reader cannot rewrite a record carrying the new source.

## Surfaces

- [x] interactive — transcript and session export
- [ ] deploy
- [x] integration — private memory protocol and versioned public turn body
- [ ] agent-behavior
