# Proposal

## Why

A child can leave its shell's Unix process group while keeping a copy of the output pipes. The shell and its other children can finish while the session still lists their job as running forever.

## What Changes

Check for live group members after the root exits, retaining the root and reading both pipes throughout. Once the group is quiet, bound the remaining pipe drain and report the real exit and captured output.

## Capabilities

### Modified Capabilities

## Impact

The platform's observation of owned Unix processes, the connector shell worker and native fixtures. Foreground time limits and signal authority are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
