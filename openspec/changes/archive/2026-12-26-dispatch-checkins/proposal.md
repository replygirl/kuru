# Dispatch due check-ins through the bound session

## Why

A due check-in must run in the selected sender's session, even when another local client drives it. Duplicating a socket or a model turn would risk a second delivery and could mix senders.

## What Changes

- Reserve due work once across the profile and prepare the owner's purpose through the current session and permission checks.
- Serve scheduled traffic over the existing connection. Use the active driver when one exists, with no alternate launch on a handoff failure.
- Charge after a fresh check of sender, session, caps and withdrawal and durably classify a single public text send.
- Add local fixtures with real app and memory processes, synthetic channels and isolated provider calls.

## Capabilities

### New Capabilities

### Modified Capabilities

- `scheduled-check-ins` — generate and account for the selected work through a live receiver and a checked session.

## Impact

Changes the app gateway and its internal local handoff, with tests and protocol documentation. Existing channel permission reviews, configuration sources and foreground delivery identifiers remain unchanged. A following change owns first enrollment and wake-up while no gateway is present.

## Surfaces

- [x] interactive — active gateway queries and concurrent stop commands
- [ ] deploy
- [x] integration — private session owner, receiver and local policy
- [x] agent-behavior — unattended turn admission
