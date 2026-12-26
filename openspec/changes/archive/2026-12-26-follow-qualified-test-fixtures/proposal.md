# Proposal

## Why

A fixture constructor with a common name and a native helper running in a separate process both escaped the pull request selector. Changes to either can break a test that runs only on main.

## What Changes

- Follow qualified fixture calls and native fixture boundaries in the delivery package's PR impact scripts.
- Exercise both misses and unrelated controls in the repository validation fixtures. Update the contributor guide.

## Impact

Existing pull request jobs gain the affected tests. Job definitions, secrets, required checks and the full suite on main stay unchanged.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [ ] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
