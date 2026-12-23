# Proposal

## Why

An active response can be stopped after ten minutes even if its provider keeps producing events. An inbound A2A request has a second turn timer that can discard a useful answer or leave cleanup to a later request.

## What Changes

- Keep the existing deadline for starting a Responses stream, including rejected requests, backoff and credential rotation. Let an accepted stream continue while it makes progress.
- Use existing provider silence detection for runtime model calls, including compaction.
- Tie each accepted A2A turn to its caller. Cancellation or disconnect signals cleanup, and the harness stays owned through settlement.
- Document the distinction between startup, silence, turn budgets and cancellation.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` — completion startup, silence and accepted streams
- `chat-harness` — inbound A2A turn lifetime and cleanup

## Impact

Native Responses connectors, runtime model calls, A2A HTTP handlers and their fixtures and references change. Model catalogs, finite retries, monetary and token accounting, parser limits and durable turn identities keep their existing contracts. Connector tests enable Tokio's existing test clock. No configuration, storage or new packages are needed.

## Surfaces

- [ ] interactive — no changes to terminal controls
- [ ] deploy — existing loopback listener
- [x] integration — Responses and inbound A2A lifetimes
- [x] agent-behavior — long model calls and cancellation
