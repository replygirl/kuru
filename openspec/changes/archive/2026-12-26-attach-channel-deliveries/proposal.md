# Proposal

## Why

A checked conversation can point to a session already open in Kuru. Requiring the person to close the session interrupts their work and loses grants that apply during that session.

## What Changes

- Hand an authorized delivery to the current local driver over its authenticated endpoint when it is idle.
- Preserve the owner's applicable grants, isolate other senders and withhold personal context from guests and groups.
- Recheck consent, authority and session evidence for the exact delivery and keep replies and one-use reviews on the selected route.
- Prove simultaneous use, revocation and recovery with real local processes and isolated platforms.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-control` — accept narrowly scoped channel work on a live driver.
- `messaging-service` — preserve authorization and delivery identity across that handoff.

## Impact

Changes the CLI and terminal host, the private socket or pipe handshake, gateway routing, runtime admission and related guides and fixtures. Ordinary clients, public control messages, stored session formats and external channel configuration remain compatible. No extra listener or service.

## Surfaces

- [x] interactive — gateway and terminal activity, review and recovery
- [ ] deploy
- [x] integration — existing checked local endpoint between Kuru processes
- [x] agent-behavior — keep guest authority and personal context scoped during an attached turn
