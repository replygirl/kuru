# Proposal

## Why

The first two npm publishes for v0.13.0 each returned success before the registry listed the new version. Release stopped after 15 seconds and needed a separate rerun to make progress. The first matching registry record arrived nearly three minutes after npm accepted the tarball.

## What Changes

Allow successful npm writes several minutes to become visible. Confirm quickly when the registry catches up, keep failed-client diagnostics prompt and stop on conflicting bytes, missing evidence or a newer release. Document the bounded wait and exercise it with simulated time and a private registry.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

This corrects the existing recoverable npm release behavior in the delivery publisher, its tests and the release operations guide. No changes to credentials, packages, installation, workflow permissions or the signed source of a running release.

## Surfaces

- [ ] interactive
- [x] deploy — post-publication Release job
- [x] integration — npm registry visibility after a successful upload
- [ ] agent-behavior
