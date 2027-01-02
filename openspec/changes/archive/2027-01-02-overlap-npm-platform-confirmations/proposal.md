# Proposal

## Why

The publisher serializes registry propagation delays even after npm
acknowledges each independent platform upload. For v0.14.1 the five
platform metadata waits added up to 1,470 seconds, although the longest
single wait was 390 seconds. A slow record can exhaust the job budget
before the other packages even reach npm.

## What Changes

- Keep one npm client at a time and inspect the entire registry inventory
  after each upload. Let acknowledged platform uploads await visibility
  together while submitting the remaining platforms in order.
- Stop writes on an uncertain response until registry evidence resolves it.
  Never offer the same bytes twice in one run.
- Require all platform records, their public downloads and a fresh complete
  inventory before offering the launcher. Keep its own confirmation and
  download mandatory.

## Capabilities

### Modified Capabilities

- `release-automation` — allow bounded overlapping visibility waits for
  successful platform uploads in the recoverable npm release.

## Impact

Changes the delivery publisher, isolated registry tests and release
recovery guide. Several acknowledged uploads can be pending if a job
stops. No changes to release job order, publishing authority, package
identities, trusted publisher configuration or dependencies.

## Surfaces

- [ ] interactive
- [x] deploy
- [x] integration
- [ ] agent-behavior
