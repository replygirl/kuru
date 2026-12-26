# Proposal

## Why

A temporary worker can answer a brief but cannot yet verify anything in the workspace. A part should be able to ask it to do a bounded task, under the same approval and execution rules, without handing over private history or leaving a command running after its job is done.

## What Changes

- Offer a worker a subset of the initiating part's native workspace tools. Honor the exact offer, existing permission and path decisions, hook and tool allowances, current instructions and cancellation.
- Retain worker tool exchanges in the private worker transcript. Return the bounded final answer to the part. Keep tool progress, refusals and exhaustion observable without publishing private payloads.
- Identify the worker and initiating part on approval requests. Close worker-owned shell jobs at worker completion through the existing native ownership machinery.
- Check the scripted runtime, direct native hooks, real commands and an isolated terminal. Nesting and operator transcript browsing remain separate changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `worker-delegation` admits worker workspace calls and private multi-step results.
- `provider-tools` distinguishes a worker's job lifetime from the session lifetime of jobs started by parts.

## Impact

Connector authorization display, background shell ownership and native tests. Runtime dispatch, actor offers, private receipts, typed activity and budget handling. Terminal tests and user documentation. No change to authentication, provider routes, service protocol, project schema or the default peer-only modes.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
