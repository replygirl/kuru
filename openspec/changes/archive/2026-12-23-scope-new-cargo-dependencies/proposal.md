# Proposal

## Why

A new direct dependency of the terminal reran every package on every host in #313 and #335. The exact lock records can identify where an addition enters this workspace and which consumers can see it.

## What Changes

- Update the delivery package's PR selection scripts to recognize strictly additive Cargo dependency changes and follow the actual workspace edges. Run complete suites for all affected owners, including consumers, alongside the existing Rust impact analysis for other edits.
- Keep the full workspace for shared settings, edits to existing external resolutions, removals and unrecognized inputs. Cover the real planners and test dispatch with Git tree fixtures and replay the motivating diffs.

## Impact

PR job selection, delivery workflow tests, shell lint and development documentation. No changes to secrets, native platform coverage, required checks, hooks, full main or release verification.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
