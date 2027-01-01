# Proposal

## Why

A foreground review needs a concrete classifier that can use the user's
chosen service. Ordinary actor requests include history and continuation
state, and trying another account after a failure would change the recipient
of the proposed action.

## What Changes

- Add fixed-endpoint Decisions and Jev classifiers with strict choice and
  probability parsing and a selectable, isolated provider completion path.
- Use the existing active route, model catalog and lowest supported effort.
  Constrain output, calls, time and the circumstances for a second pass.
- Allow a local terminal submission to attach this reviewer without enabling
  it on background work, other transports or plain driver submissions.
- Exercise wire contracts, account boundaries and incomplete responses with
  local fixtures. Document the new data flows and limits.

## Capabilities

### New Capabilities

### Modified Capabilities
- `automatic-permission-review`: Isolated routing for native decisions, compatible completions and an optional named reviewer.

## Impact

Connector provider interfaces and permission review, runtime submission
controls, deterministic tests and architecture documentation. Use the
existing HTTP stack and the optional TYPESAFE_API_KEY environment variable.
No stored credentials, UI defaults or new release steps.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
