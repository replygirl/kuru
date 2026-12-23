# Proposal

## Why

A function and method can share a Rust name. On the isolated restore repair (6c0aaacc to a7a08dcd), this stopped the selector at `restore` even though an unchanged set of native tests called it directly.

## What Changes

- Trace edited declarations through name collisions and literal command invocations in `packages/kuru-delivery/support/pr-impact.awk`.
- Exercise mixed edits, qualified callers and receiver calls with the existing temporary repository in `packages/kuru-delivery/tests/repo_validation.rs`. Describe the limits in `docs/development.md`.

## Impact

Existing PR jobs may run more relevant tests. No new jobs, dependencies, credentials, workflow permissions, required statuses or changes to the full main suite.

## Surfaces

- [ ] interactive
- [ ] deploy — selector inputs only. The runner topology and execution environment are unchanged.
- [ ] integration
- [ ] agent-behavior
