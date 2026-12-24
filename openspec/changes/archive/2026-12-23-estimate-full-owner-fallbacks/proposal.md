# Proposal

## Why

The planner estimated PR #380 from cross-package matches alone. A changed
package without a local match correctly ran its full suite, sharing a
worker with three other packages and exhausting the Windows time limit.

## What Changes

- In `packages/kuru-delivery/support/pr-tests.sh`, make the same full-owner
  and filter decisions available to `pr-checks.sh` for the worker estimate.
- Cover a large owner with no local match, a deleted test, and an ordinary
  focused selection in `packages/kuru-delivery/tests/repo_validation.rs`.
  Document the distinction in `docs/development.md`.

## Impact

The existing large-selection threshold, authorization, filters and CI
timeouts stay intact. A fallback can move an existing package to its own
worker. No change to secrets, required checks, application code or main CI.

## Surfaces


<!-- Check every surface this change touches; each drives a verification/design expectation (soft). -->
- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [x] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
