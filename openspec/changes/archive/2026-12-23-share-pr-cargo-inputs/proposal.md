# Proposal

## Why

The PR workflow uses a different Cargo test debug setting from the jobs that populate its read-only caches. PR workers miss their restore prefixes on all three hosts, including when no dependencies changed.

## What Changes

- Align the Cargo environment of `.github/workflows/pull-request.yml` with its native installation and quality lint producers.
- Record the cache contract in `docs/development.md` and compare the producer and consumer settings in `packages/kuru-delivery/tests/release_workflow.rs`. Check workflow calls by the job's parsed `uses` field so YAML comments cannot create a false call.

## Impact

All Rust PR workers can reuse installed dependency builds. The planner, test scope, bundle verification, write permissions, secrets, required checks, coverage and release jobs are unchanged.

## Surfaces

- [ ] interactive
- [x] deploy — pull request job environment
- [ ] integration
- [ ] agent-behavior
