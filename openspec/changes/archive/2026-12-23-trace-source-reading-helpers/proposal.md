# Proposal

## Why

A Rust test can read sources through a helper. Replaying the change that added a query in `history/origin.rs` produced 548 local filters and missed the workspace reader behind a nested directory walker.

## What Changes

- Teach `packages/kuru-delivery/support/pr-impact.awk` and its shell caller to trace source inspection through helpers, retaining the enclosing function after a local declaration.
- Add synthetic Git changes to the delivery planner tests and describe the inputs in the contributor guide.

## Impact

PR selection includes readers of edited source trees, including a scanner of multiple packages. No new service, secret, trigger, required check or release operation. Preserve full-owner fallback and the main coverage gate.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [x] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
