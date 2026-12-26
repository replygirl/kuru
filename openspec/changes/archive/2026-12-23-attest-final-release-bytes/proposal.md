# Proposal

## Why

Kuru checks every release archive against SHA256SUMS, but both files arrive through the same channel. A verifier also needs a signed link from those final bytes to the version commit actually compiled. The workflow starts on an earlier commit and can reuse a previously compiled Windows ARM64 engine.

## What Changes

- Measure every final archive and the manifest, validate the exact compressed Dolt bytes in each executable and preserve the build receipt of an engine restored from cache.
- Issue GitHub build provenance and a Kuru engine and source statement in a compilation-free Release job. Have a separate job verify the signatures, subjects, workflow, dispatch and compiled source before staged acceptance.
- Document verification and evidence needed for a SLSA assessment. Keep publishing, pin refresh and npm delivery separate from this first provenance change.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-automation` binds the immutable candidate to the authorized Release workflow and both source identities.
- `embedded-runtime` distinguishes pinned upstream engine bytes from Kuru's own pin-checked build.

## Impact

Touches the Release and bundle-build workflows, maintenance-only Rust helpers and tests in kuru-delivery, dependency pins if needed, and release documentation. The signer gets narrow job-local GitHub permissions. No deployment is performed by this change. Installers, update, runtime provisioning, shipped inventories and previous releases are unchanged.

## Surfaces

- [x] interactive — delivery maintenance commands and diagnostics
- [x] deploy — Release job graph and permissions, engine cache receipts
- [x] integration — GitHub artifact attestations and GitHub CLI verification
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
