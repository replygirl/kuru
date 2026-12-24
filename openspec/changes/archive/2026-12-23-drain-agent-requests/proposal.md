# Proposal

## Why

A server operator needs a reliable way to stop accepting requests, let active turns finish and choose when to cancel them. SIGTERM and SIGHUP currently bypass cleanup on Unix, and Ctrl+C cancels work immediately.

## What Changes

- Install Unix interrupt, terminate and hangup handling or Windows interrupt and break handling before announcing readiness.
- Stop admitting new turns on the first signal, including queued work and incomplete requests. Let accepted turns finish. A second signal cancels those turns and still awaits cleanup.
- Use the same harness teardown on ordinary and failed server exits. Prove real process behavior with isolated local stores.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat-harness` covers the ingress signal and admission boundary and settled turn ownership.

## Impact

Changes runtime A2A serving, CLI cleanup, local lifecycle tests and operator documentation. Wire requests, credentials, model behavior, memory format, session claims and endpoint selection stay unchanged.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
