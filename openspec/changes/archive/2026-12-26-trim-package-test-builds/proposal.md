# Proposal

## Why

A macOS pull request job compiled the memory test target for over fourteen minutes before running its first selected case. Optimization for the size of the instrumented application is unnecessary in stand-alone library tests.

## What Changes

- In `packages/kuru-memory/mise.toml` and `packages/kuru-core/mise.toml`, turn off optimization of the package under test in its ordinary test command.
- Explain the scope in `docs/development.md`.

## Impact

Local and pull request library tests use the same Cargo targets, inputs and filters. No change to job topology, secrets, coverage partitions, application builds, installation or required checks.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
