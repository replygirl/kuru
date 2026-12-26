# Proposal

## Why

The Windows runtime job on f3f8d3e9 terminated during the real moved-context regression. A stack overflow during this test prevents both the layout checks and the subsequent cleanup checks from completing.

## What Changes

Measure the futures retained while opening and reopening the project. Bound the oversized construction at its source while retaining ordinary thread sizes, direct ownership and close-on-exit semantics.

## Capabilities

### Modified Capabilities

## Impact

Memory construction and its runtime layout coverage. No database format, thread setting, fixture behavior or provider changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
