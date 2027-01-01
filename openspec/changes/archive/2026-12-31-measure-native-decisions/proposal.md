# Proposal

## Why

A single label cannot show whether a second question catches a missing authorization or simply slows down review. We need to compare the same synthetic actions under the actual classifier protocols, separate any savings on concurrent reads and bound spending before a request leaves the runner.

## What Changes

- Measure single verdicts, independent questions on one action and groups of actions with shared intent on Decisions and Jev.
- Evaluate the completion route on the same cases with discounted Anthropic Message Batches.
- Verify that eligible parallel reads need zero classification requests.
- Add an explicitly dispatched, trusted main workflow. Exercise request limits, scoring and failure paths offline in ordinary checks.

## Capabilities

### New Capabilities

### Modified Capabilities

- `behavior-evaluations`: controlled provider comparisons and cost limits

## Impact

- Connector test modules and runtime evaluation fixtures, owning mise tasks, contributor docs and a read-only GitHub Actions workflow.
- Manual runs can send synthetic inputs to the selected services using dedicated evaluation secrets. No runtime behavior or publication changes.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [x] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [x] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
