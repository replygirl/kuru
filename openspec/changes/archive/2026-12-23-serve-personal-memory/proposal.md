# Proposal

## Why

A mode may need to reach one person's durable records in several authorized projects. Each project must keep its own private histories and drivers, even when both projects are active at once.

## What Changes

- Add private storage and service admission for an existing verified personal identity.
- Reuse the existing Dolt owner, attachment, lifecycle and write receipts with strictly separate project and personal addresses.
- Expose bounded reads and receipted writes for durable notes and named stores through a narrow personal view.
- Verify independent projects, competing clients, changed identity and owner recovery. Keep terminal choices, author grants, maintenance commands and dream publication in subsequent changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `personal-memory` adds checked store and service ownership and durable access.

## Impact

- Changes `packages/kuru-memory` admission, owner startup, storage, private service protocol and behavior tests.
- Documents physical placement and isolation in memory and architecture documentation.
- Reuses private protocol 2.16 without a wire change. No SQL migration, change to existing project paths, interactive command, provider request or prompt change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — private service, native ownership, SQL and storage
- [ ] agent-behavior
