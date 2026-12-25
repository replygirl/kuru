# Proposal

## Why

A checked store and an informed project choice are in place. A mode now needs a way to let one part remember across projects while keeping the other parts' notes and every project's conversations private.

## What Changes

- Allow a mode to place specific seeded parts' notes, canonical relationships' notes or declared stores in personal memory. Keep all built-ins project-only and preserve existing visibility decisions and grants.
- Resolve the selected store and recipient for authorized local work. Admit only bounded, labelled rows to the intended actor. Recheck private permission and target identity before dispatch, including retries.
- Require explicit personal targeting for `remember`, retain writer and origin evidence and reconcile lost replies in the selected store. Withhold undeclared, disabled or stale targets without routing a write elsewhere.
- Refuse mixed-scope dream publication until both candidates can be settled together. Paired settlement, episodes, profile and search are separate changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-visibility-memory` gains declarations and actor grants for personal records.
- `personal-memory` gains controlled request context and explicitly targeted writes.

## Impact

Changes mode resolution, grants, bounded store access, actor context, tool admission and the pre-send boundary in the four domain packages. Reuses the existing owner, private selection and recipient approvals. No new SQL tables, visible user decision or provider configuration. Update mode, command and memory guidance and include native store tests and captured provider requests.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — checked stores, credentials, private authority and actor dispatch
- [x] agent-behavior — authorized context, tools, disabled cases and stable built-in behavior
