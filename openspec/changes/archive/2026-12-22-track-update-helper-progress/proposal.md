# Proposal

## Why

The Windows parent stops waiting after two minutes even when the trusted helper is making verified copies of large executable images. It can report a failed handoff while the helper is still publishing, leaving a recoverable but confusing result.

## What Changes

- Allow only a complete, increasing progress frame on the existing private connection to renew the silence limit while awaiting publication.
- Report real helper work, including bounded image reads and writes. Preserve the current identity and byte checks, retained leases and failure reconciliation.
- Exercise the actual framed handoff with a controlled clock. Keep previously released updater fixture limits distinct from a product deadline.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The protocol is private to two copies of the same verified image. No release, installation layout, receipt, platform API or public protocol changes. The work touches the delivery updater, native fixture and installation documentation.

## Operational surface

Publication remains under the installation lease. A progress observation cannot authorize replacement, confirm success, release a lease or permit deletion of an in-use candidate. Preserve the terminal acknowledgment and checked verification of the installed bytes.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
