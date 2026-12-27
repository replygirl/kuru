# Proposal

## Why

A running gateway replaces each channel's status as its connection changes.
The status command can read the old file while the next state is published and
then fail identity verification, consistent with the error in the [Slack replay check](https://github.com/replygirl/kuru/actions/runs/52041533342/job/160913016101).

## What Changes

- Allow a live status reader and the receiver to overlap during publication.
- Discard a displaced snapshot and check the current file once more. Keep
  rejecting ambiguous, unsafe or invalid state and a displaced receiver lock.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Limited to the gateway status reader and its filesystem and command tests in
`apps/kuru-tui`. No change to credentials, delivery decisions, protocols,
storage format, dependencies or command syntax.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
