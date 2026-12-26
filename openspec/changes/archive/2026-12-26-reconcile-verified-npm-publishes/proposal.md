# Proposal

## Why

A staged Windows release can start its native npm test before the speech model has been prepared. A successful npm publish can also appear to fail when the first registry read returns older metadata. Unrelated failures currently point maintainers to publisher setup even when the client timed out or the registry rejected a package.

## What Changes

Prepare both bundled inputs before building the native npm test. Confirm each immutable package with a bounded series of registry reads. Keep progress visible and report safe failure categories when registry evidence is missing. Preserve the existing refusal to supersede a newer release.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-automation` clarifies fresh-host prerequisites and recovery while a recently published version remains invisible.

## Impact

Only the delivery package's native task, npm release helper, contract and loopback fixtures, maintainer guidance and release spec are affected. The workflow keeps its existing publishers, permissions, clients and package identities.

## Surfaces

- [ ] interactive
- [x] deploy — Windows and Unix native acceptance and the existing trusted publisher
- [x] integration — public npm metadata and the pinned npm client
- [ ] agent-behavior
