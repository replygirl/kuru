# Proposal

## Why

Provider classification can consume an account allowance and disclose tool
arguments to a service. People who choose local review need a verified,
removable model and a portable inference layer. In small synthetic trials,
unconstrained tiny models sometimes approved clear violations.

## What Changes

- Embed a CPU-only classifier behind the connector reviewer interface.
  Load optional, pinned data on demand and release it after inactivity.
- Verify downloaded model and tokenizer bytes before private publication and
  before loading. Support status, cancellation, reinstallation and removal.
- Constrain the cases where a small model can approve a request. Measure
  actual allow and unsafe acceptance rates separately from raw predictions.

## Capabilities

### New Capabilities

### Modified Capabilities
- `automatic-permission-review`: Locally verified inference with explicit downloads and independent limits on automatic approval.

## Impact

Connector dependencies and lockfile, permission reviewer, internal
development checks, model attribution and architecture notes. The terminal
offer, persistence and controls follow separately. No bundled weights, new
local service, provider keys or background download.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
