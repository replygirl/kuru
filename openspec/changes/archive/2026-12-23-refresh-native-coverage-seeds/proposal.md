# Proposal

## Why

All eight Windows coverage jobs restored an exact seed but recompiled 421 crates after a profile edit. The slowest build took 25m44s and partition 8 reached its deadline while tests were still succeeding.

## What Changes

- Include root and member Cargo manifests and the Rust toolchain in the dependency keys in `.github/workflows/native-tests.yml` and `.github/workflows/ci.yml`.
- Allow cold rebuilds within the existing native partition job by increasing its maximum from 45 to 55 minutes, including the same 10 minutes reserved for diagnostics.
- Verify workflow inputs in the delivery tests and describe the behavior in `docs/development.md`.

## Impact

A profile, toolchain or feature change can populate a fresh immutable seed. Older dependencies remain available for partial reuse. No added jobs, credentials or skipped tests. Artifact verification, cleanup, test budgets inside Kuru and the 95% threshold stay in force.

## Surfaces

- [ ] interactive
- [x] deploy — existing native test jobs, dependency seed restoration and publication
- [ ] integration
- [ ] agent-behavior
