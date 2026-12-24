# Proposal

## Why

A changed HTTP fixture registered with `post(complete)` missed one unchanged shell test in the combined PR plan. Several independent integration targets have functions called `complete` and `start`.

## What Changes

- Follow function paths used as HTTP handlers and resolve calls within changed integration tests in `packages/kuru-delivery/support/pr-impact.{sh,awk}`.
- Cover collisions, unchanged callers and the full-package fallback in `packages/kuru-delivery/tests/repo_validation.rs`. Document the trace in `docs/development.md`.

## Impact

PR native test selection may widen within affected targets. Workflow jobs, credentials, merge requirements, hooks and full main coverage stay the same.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
