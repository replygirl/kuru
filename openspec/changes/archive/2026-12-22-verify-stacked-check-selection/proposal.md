# Proposal

## Why

Run 51203278528 selected the intended delivery checks and then failed a release workflow assertion which still required the base-branch tip. A stacked merge must compare to its actual first parent.

## What Changes

- In `packages/kuru-delivery/tests/release_workflow.rs` verify the checkout, the submitted PR head and the actual first-parent comparison. Keep the existing native installation assertions.

## Impact

The existing delivery tests exercise the workflow contract. No application, permissions or extra jobs.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
