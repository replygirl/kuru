# Proposal

## Why

Updating two comments about installation tests caused every native package to run on PR 425. New workspace dependencies lose their owner information when a feature list spans several lines or Cargo qualifies an existing dependency name with its version.

## What Changes

- In `packages/kuru-delivery/support/pr-cargo.awk` and the PR planner, distinguish pure manifest commentary from dependency changes and recognize complete added feature lists.
- Follow each affected owner and its transitive consumers when a lockfile edge gains an explicit version. Keep unresolved changes broad.
- Cover the changes in isolated Git trees and explain the boundaries in the developer guide.

## Impact

Changes the selection in PR checks. Secrets, permissions, required checks, platform coverage and the full main suite stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
