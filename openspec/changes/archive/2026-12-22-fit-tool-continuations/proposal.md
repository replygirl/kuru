# Proposal

## Why

A turn with eight paged reads can exceed its 12,000-token window even
after optional rows are removed. The result allowance is calculated before
a possible automatic compaction changes the required continuation.
A shell cancellation regression also mistakes permission-worker readiness
for completion of the native command.

## What Changes

- Size receipts against the continuation including the cost of mandatory
  summary context. Preserve the final preflight and existing recovery pages.
- Synchronize the cancellation race with real native completion while
  preserving denial before launch and retained ownership after launch.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Kuru's runtime actor, connector projection and native shell fixture. No new
configuration, dependencies, memory format or provider changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — continued requests after tools
