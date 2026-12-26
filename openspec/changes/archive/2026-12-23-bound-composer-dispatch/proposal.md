# Proposal

## Why

The integrated terminal branch at `5188d6ca` aborts on the default test stack in `queue_stops_when_real_session_selection_or_a_picker_settles`. Running that single real-memory test on macOS without the pending composer changes reproduces the overflow. The existing queue behavior needs to remain testable through session selection and picker settlement.

## What Changes

Bound the retained asynchronous operation at a narrow call boundary. Keep the native stack, the real memory owner, the normal review path and all assertions.

## Capabilities

### Modified Capabilities

None. The queue contract is unchanged.

## Impact

The TUI's integrated queue checks and their shared runtime catalog dispatch boundary. No dependency, schema or command changes.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
