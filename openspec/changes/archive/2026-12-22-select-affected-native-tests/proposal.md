# Proposal

## Why

Ubuntu cannot exercise Windows terminal paths, and even tests shared by all hosts can depend on native path semantics. Selecting only tests that changed at the same time as a helper can also miss unchanged callers.

## What Changes

- Extend the delivery package's PR scripts to follow touched Rust functions to caller tests and select native runners from the actual merge diff.
- Run selected cases concurrently across the relevant hosts in `.github/workflows/pull-request.yml`. Require every scheduled result in the existing gate.
- Prevent superseded full runs from starting failure aggregators during cancellation. Keep all completed-run checks and thresholds.
- Test the selectors, workflow dependencies and failure paths and update contributor guidance.

## Impact

Read-only pull request checks, full CI aggregation and delivery tooling fixtures. No secrets, release changes, application dependencies or new required check names.

## Surfaces

- [ ] interactive — no application changes
- [x] deploy — hosted CI execution
- [ ] integration — no new service
- [ ] agent-behavior — no model interaction
