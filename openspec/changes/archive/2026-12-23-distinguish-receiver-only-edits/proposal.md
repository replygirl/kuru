# Proposal

## Why

An edit to a session method also selected the unrelated hook cleanup path.
A replay showed that this one edge added 143 runtime tests to an MCP diff.

## What Changes

- In `packages/kuru-delivery/support/pr-impact.awk`, distinguish bare calls to
  a same-named free function from calls to a method with an explicit receiver.
- Exercise free, receiver, qualified, ambiguous and mixed edits in
  `packages/kuru-delivery/tests/repo_validation.rs`. Describe the boundary
  in `docs/development.md`.

## Impact

The PR selector retains uncertain references, dependency tracing and the
full-package fallback. Jobs, required checks, secrets, application code and
main coverage are unchanged.

## Surfaces


<!-- Check every surface this change touches; each drives a verification/design expectation (soft). -->
- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [ ] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
