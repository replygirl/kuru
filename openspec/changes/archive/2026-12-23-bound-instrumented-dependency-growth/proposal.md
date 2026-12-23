# Proposal

## Why

The instrumented native installer input grew by 4,030,080 bytes on macOS in this stack alone. Ubuntu previously exceeded the updater limit and more growth in shared dependencies leaves little margin.

## What Changes

- Measure the Cargo test profile with smaller code generation for dependencies. Choose the smallest scope that leaves room for the evolving harness.
- Record the trade-off in docs/development.md and exercise the existing instrumented install and update path.

## Impact

Cargo.toml test build settings apply to local tests, native and coverage CI workers. No changes to release builds, required checks, credentials, application code or accepted archive sizes.

## Surfaces

- [ ] interactive
- [x] deploy — native test builds
- [ ] integration
- [ ] agent-behavior
