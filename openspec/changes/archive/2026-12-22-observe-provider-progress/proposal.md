# Proposal

## Why

The catalog can arrive in bounded, regular fragments and still exhaust the whole request clock. The same problem discards diagnostic classifications and canary observations. A valid server retry delay can be rejected before a second attempt or mistaken for a silent provider by the runtime.

## What Changes

- Check response startup on each attempt, then observe each bounded body read. Use those same outcomes in the isolated subscription canary.
- Honor representable retry minimums within the existing send counts. Keep cancellation effective during pacing and preserve the single-rotation authority.
- Tell the actor when the connector is observing a rejected response or waiting for the next authorized attempt. Keep the existing silence policy for successful streams.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` — separate transport silence, retry timing and credential authorization.
- `connector-compatibility` — make canary results depend on the actual catalog and completion.

## Impact

Touches provider transport, retry accounting, the actor progress observer and documentation. No credential format, route, endpoint, invocation budget, dependency or stored memory changes.

## Surfaces

- [x] interactive — failures, cancellation and canary outcome
- [ ] deploy — no deployment changes
- [x] integration — provider HTTP, SSE and credential rotation
- [ ] agent-behavior — no prompt or model policy changes
