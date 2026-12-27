# Proposal

## Why

A part can already hand a bounded task to a private worker. An assignment with independent checks can benefit from overlapping provider requests and a worker may need one of those checks performed separately. The person should be able to rely on the same turn budget and cancellation even in that case.

## What Changes

- Let an eligible mode bound worker depth and direct fan-out. Refuse invalid limits before activation and preserve peer-only modes.
- Admit child workers through the same permissions, originating part and shared turn allowance. Keep the brief and bounded result with the immediate requester. Record each child's private transcript separately.
- Overlap eligible sibling inference within available provider capacity. Keep effects, budget decisions and results in proposal order. Stop and settle all pending work on interruption.
- Exercise controlled completion orders, one permit, nested refusals, headless exhaustion, a live native command and the built-in dispatch fixtures. Document limits and public activity.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `worker-delegation` adds nested handoffs, bounded sibling execution and cancellation across the tree.
- `mode-policy-contract` permits checked declaration of depth and fan-out limits.

## Impact

Core work declarations and validation, runtime tool dispatch and worker lifetime, typed limits, terminal and headless output, provider and memory fixtures, architecture, configuration and usage. The existing memory shape already carries parent identity. No schema, private protocol, provider implementation, account or dependency changes.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
