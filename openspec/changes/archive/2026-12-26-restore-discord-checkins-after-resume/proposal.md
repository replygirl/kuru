# Proposal

## Why

The Discord receiver reports an outage when reconnection fails, suspending scheduled check-ins. The socket then silently consumes the successful resume notification, so a quiet room stays blocked while an addressed replay can restart check-ins too early.

## What Changes

Restore eligibility on the verified resume in the original session after processing replayed events. Keep held withdrawals ahead of new contact, retain the usual due and charge checks, and let quiet accounts recover without a new message.

## Capabilities

### Modified Capabilities

## Impact

Discord session progress and the connected inbox in `kuru-gateway`, the foreground receiver and check-in scheduling path in `kuru`, their focused loopback tests and protocol documentation. Registration, credentials, persisted state and cap policies remain unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Discord Gateway dispatch and the foreground scheduler
- [ ] agent-behavior
