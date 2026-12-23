# Proposal

## Why

Changing a nested argument description selected eight tests locally but missed the command-tree audit. The selector follows edited Rust types into functions but skips fields in unchanged enclosing declarations.

## What Changes

- Teach `packages/kuru-delivery/support/pr-impact.awk` to link a named field's declared type to its containing structure or enum, including nested wrappers.
- Exercise transitive selection and unrelated branches in `packages/kuru-delivery/tests/repo_validation.rs` and describe limits in `docs/development.md`.

## Impact

Only the existing PR selection step changes. No new jobs, secrets, checks or application dependencies. Preserve the full fallback and main coverage gates.

## Surfaces

<!-- Check every surface this change touches; each drives a verification/design expectation (soft). -->
- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [x] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
