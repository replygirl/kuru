# Proposal

## Why

Some modes want to hand a task to a short-lived worker without treating a peer as a supervisor or exposing an existing part's history. A worker's requests need the same explicit permission, shared capacity and durable accounting as an originating turn.

## What Changes

- Admit an opt-in `delegate` call with a single checked brief. Keep the default peer-only modes unchanged. Use deterministic relative ceilings for mixed handoffs.
- Run a first level of workers outside the roster with a turn-wide tool and hook budget, bounded starts, per-worker inference and retry limits, cancellation and a borrowed provider permit.
- Charge each request to the originating part, retain its private transcript and return a bounded attributed receipt. Project progress and limits through typed events, the terminal and headless output.
- Exercise scripted agents, native provider retries and the permission gate. Leave worker tool dispatch, nesting and private operator commands for the next slices.

## Capabilities

### New Capabilities

- `worker-delegation` defines a checked runtime handoff, lifetime, budget and attribution.

### Modified Capabilities

- `mode-policy-contract` activates the existing worker destinations and mixed weights.
- `context-usage-accounting` records worker inference and charges every attempt against the worker's request allowance.

## Impact

Core declarations and ledger types, connector permission and provider boundaries, the private accounting protocol pin, runtime dispatch and typed event projection, command and permission documentation, native and scripted tests. No new database, login, external transport, model selection rule, user setting or background service.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
