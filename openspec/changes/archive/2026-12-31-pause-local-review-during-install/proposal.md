# Proposal

## Why

Reinstalling a local reviewer keeps the old verified file available until replacement. A turn already holding the warm reviewer can therefore approve an action while the terminal promises to ask during download. A concurrent preferences save failure can also disable the normal command path and strand the cancellation command.

## What Changes

- Suspend local approval for every handle in the initiating terminal while installation or removal is pending. Resuming after a failure still requires a valid installed model.
- Keep local download cancellation available even when the checkout preferences are stale and the review session is unavailable.
- Exercise both cases without a network transfer and repeat the opt-in terminal lifecycle.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Local reviewer readiness, terminal model management and permission command dispatch. No permission rule, network endpoint, file format or reviewer selection changes.

## Surfaces

- [x] interactive — download, removal and cancellation in rich and plain terminals
- [ ] deploy — unchanged
- [ ] integration — unchanged
- [x] agent-behavior — local automatic decisions pause during model changes
