# Proposal

## Why

Cancelling a provider call can drop the future writing an observed usage report. The managed memory owner may already have committed that write. Losing its reply makes the client refuse further writes, turning an ordinary cancellation into an accounting failure for the turn and its peers.

## What Changes

Keep ownership of an in-flight usage observation until the ledger replies. Cancel provider I/O promptly, finish that same observation and settle the invocation. Preserve the existing response to a genuinely lost reply. Cover both partial and terminal observations with a managed-service regression.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The runtime observer and its managed-memory accounting fixtures. The existing ordered observation and durable accounting specifications already require these outcomes. No public API, data format, protocol, provider policy or dependency changes.

## Surfaces

- [x] interactive — cancellation during an active turn
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
