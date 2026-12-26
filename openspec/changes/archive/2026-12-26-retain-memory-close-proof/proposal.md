# Proposal

## Why

A local close removes the server's pools and supervisor before waiting for them. When the wait is cancelled or fails, another clone can mistake the empty slots for a completed shutdown and release the shared publication lock. The independent engine lease still guards a new engine, yet close has not established its own success.

## What Changes

Keep the admitted teardown running if a local caller stops waiting. Require a completed pool drain and the exact owner's successful reap before returning close success or releasing local publication. Preserve repeated success after a confirmed close and leave failure distinguishable from success.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

This implementation correction is confined to local shutdown and isolated lifecycle fixtures in kuru-memory. It preserves the existing shared-store contract and introduces no service, schema, protocol or configuration changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
