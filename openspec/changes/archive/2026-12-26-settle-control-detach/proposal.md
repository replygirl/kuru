# Proposal

## Why

A local control relay forwards the host's explicit session detach receipt and continues reading. If its caller then closes standard input before the host's EOF arrives, the relay can try to detach twice and report failure after the person has received success.

## What Changes

Stop after forwarding an acknowledged detach. Preserve the ordinary hidden detach when the client closes input without asking to disconnect.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The local relay in the terminal app and its framed input and native process fixtures. No changed protocol fields, session ownership, compatibility requirement or grant.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — local JSON-RPC relay completion
- [ ] agent-behavior
