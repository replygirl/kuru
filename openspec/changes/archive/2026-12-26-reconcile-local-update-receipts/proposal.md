# Proposal

## Why

An update from a Windows development build over 128 MiB can leave an older installed release unable to update again. The released updater reopens the helper from a finished receipt and rejects its size. The PowerShell installer also refuses valid recovery receipts before it can verify the helper.

## What Changes

Accept local image records through 256 MiB in the bootstrap while preserving the 128 MiB limit on replacements. Retire incompatible completed receipts after verified cleanup under the installation lock. Keep evidence through interruption, pending cleanup and rollback.

## Capabilities

### Modified Capabilities

## Impact

Windows update helper, stock PowerShell bootstrap, native fixtures and recovery guidance. No receipt schema, dependency, release ceiling or public command changes.

## Surfaces

- [ ] interactive
- [x] deploy — Windows update and recovery
- [ ] integration
- [ ] agent-behavior
