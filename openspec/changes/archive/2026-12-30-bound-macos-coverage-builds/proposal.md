# Proposal

## Why

The macOS instrumented executable reached 268,549,960 bytes and the checked private copy refused it at 268,435,456 bytes. Its coverage partition stopped before exercising offline installation and update.

## What Changes

- In `.github/workflows/native-tests.yml`, reduce compiler metadata in macOS coverage builds using the existing Linux test setting.
- Select the profile once for the shard job and include it in the dependency seed key. The OS and mode prefix still permits partial reuse of earlier seeds.
- Check the covered build environment in `packages/kuru-delivery/tests/release_workflow.rs` and update the coverage notes in `docs/development.md`.

## Impact

Only instrumented macOS partitions get a different test build. All native shard jobs can refresh their dependency seeds once under profile-specific keys. The archive limit, private snapshot limit, full coverage inventory and counters, 95% gate, release builds, permissions and secrets stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
