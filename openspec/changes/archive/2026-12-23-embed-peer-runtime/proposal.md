# Proposal

## Why

Rust hosts need peer turns and permission reviews without implementing a terminal client or owning the private memory protocol. Exposing the mutable harness would also expose ways to rewrite the state that determines who speaks.

## What Changes

- Add a narrow `kuru::sdk` library API for an in-process pool, workspace review, public observations, tool decisions, cancellation and awaited shutdown.
- Provide a dispatch function for the host executable's own bundled memory service and supervisor entry points.
- Exercise a sample Rust host as a separate native process. Document the public compatibility promise and integration steps.

## Capabilities

### New Capabilities

- `rust-host` — in-process embedding with retained workspace authority and private memory ownership.

## Impact

Changes the application library, native test fixtures, bootstrap dispatch and documentation. Reuses the existing runtime, provider, launcher, storage and control services. No separate server, credential route, terminal process or database installation. Extension package distribution is a separate increment.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — public Rust host API and subprocess boundaries
- [ ] agent-behavior
