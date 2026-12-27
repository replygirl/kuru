# Proposal

## Why

A Windows platform test can wait behind app and database tests on a pull
request. Windows on Arm currently sees that change only in the full CI run.

## What Changes

- Give edits under `packages/kuru-platform/src/windows` a dedicated platform
  test batch in `packages/kuru-delivery/support/pr-checks.sh`.
- Include that selected task on Windows on Arm in
  `.github/workflows/pull-request.yml` and check the native Rust host.
- Exercise the planner and workflow in the delivery tests and document the
  scheduling rule in `docs/development.md`.

## Impact

The existing required gate covers the additional Windows worker. Test filters,
secrets, permissions, release jobs and the full main checks stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
