# Proposal

## Why

The first main run with Rust 1.101 recorded 4,324,806,952 raw profile bytes in one macOS partition, over its 4 GiB bound. The same partition on the old graph produced 4,107,043,984 bytes for the same 2,294 files.

## What Changes

- Align macOS with the other eight-partition workspace jobs in `.github/workflows/native-tests.yml`. Cap concurrent macOS partitions at four so the installation job can run alongside them.
- Update the CI-only partition table and checks in `packages/kuru-delivery` and the coverage guidance in `docs`.

## Impact

The macOS partition matrix can take two waves. Retain every test, the per-partition limits, receipt agreement, OS modes, runner deadlines and 95% coverage gates. No new secrets or permissions.

## Surfaces

- [ ] interactive — user-facing behavior
- [x] deploy — CI job scheduling
- [ ] integration — third-party contracts
- [ ] agent-behavior — prompt or model choices
