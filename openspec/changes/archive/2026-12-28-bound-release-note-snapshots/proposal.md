# Proposal

## Why

[Release 52319375940](https://github.com/replygirl/kuru/actions/runs/52319375940/job/161865973712) failed before Communiqué ran. Kuru tried to concatenate 217,651 bytes of product guides into a 100,000-byte notes context. The fixed product summary also predates the six built-in modes and optional shell restrictions.

## What Changes

Give Communiqué the introduction and exact source path for each selected page and direct it to use the checked-out files for details. Preserve short pages, the initial commit inventory and the existing hard bounds. Correct outdated product guidance and exercise the oversized input with isolated release fixtures.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The existing release-automation contract still applies. The changes affect `packages/kuru-delivery/src/notes.rs`, its release fixtures, the product text in `communique.toml` and `docs/release.md`. The workflow, accounts, model, version policy and application remain unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [x] integration
- [x] agent-behavior
