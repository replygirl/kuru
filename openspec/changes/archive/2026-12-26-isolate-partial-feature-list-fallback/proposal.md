# Proposal

## Why

The existing partial feature regression compares two identical lockfiles. An unrelated missing-edge fallback selects the full suite even if the parser accepts the partial list.

## What Changes

Use one real dependency edge with both a narrow control and a partial workspace feature edit. Verify the difference with the real planner and a temporary isolated mutation.

## Impact

PR impact planner tests only. Leave production selection, Git hooks and full main coverage unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
