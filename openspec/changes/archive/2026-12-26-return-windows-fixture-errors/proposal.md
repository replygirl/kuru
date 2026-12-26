# Proposal

## Why

The Windows all-features library includes console input verification behind test-support. Its decode and waiter checks still used unchecked extraction, and the security probe assumed that a control launch could never request a policy. The tightened panic lint rejects these Windows targets.

## What Changes

Report a missing record, a failed wait thread and a policy request for the ordinary control launch through each fixture’s existing error channel. Check Windows-only code paths against the existing lint while keeping the assertions on observed behavior.

## Capabilities

### Modified Capabilities

## Impact

Windows platform fixtures only. Keep the shipping panic lints and the native scenarios intact.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
