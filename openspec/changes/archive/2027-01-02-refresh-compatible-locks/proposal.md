# Proposal

## Why

A final resolver check found compatible transitive releases after the initial dependency update. The direct pins still match upstream.

## What Changes

- Update `Cargo.lock` to thiserror and thiserror-impl 2.0.32 through Cargo.
- Update `apps/kuru-docs/package-lock.json` to property-information 7.3.1 and hast-util-to-html 9.1.0 through npm.

## Impact

Native builds and VitePress will use the refreshed locks. Keep all workspace pins, the Rust minimum, package-owned toolchains, release checks and workflow permissions intact.

## Surfaces

- [ ] interactive — no UI contract change
- [ ] deploy — no workflow or runtime topology change
- [x] integration — upstream error derivation and HTML serialization
- [ ] agent-behavior — no changes
