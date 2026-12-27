# Design

## Context

Legacy sessions use stdio notices and optional HTTP GET listeners. The stateless revision requires a distinct request ID, subscription acknowledgment and notification filter. Kuru already coalesces list dirtiness per admitted alias and rechecks before the next offer.

## Goals / Non-Goals

Use one bounded subscription per current alias. Cover all three lists and explicit page lifetimes. Keep legacy behavior and admission requirements. Exclude per-resource updates, new polling, long-running task extensions, server changes and additional authority.

## Decisions

1. Route subscription messages through the one native stdio worker. A second reader could consume tool replies or lose partial frames. Use a separate POST response and the existing supervised listener on HTTP.
2. Validate the acknowledgment and notification IDs against the originating request. Restrict changes to the intersection of requested and acknowledged lists. Treat a confirmed end independently of the active call. Reconnect a broken HTTP stream with pacing and a new request.
3. Update only the bounded alias signal when notices arrive. Compare the earliest advertised page expiry at an eligible offer boundary. A periodic refresh worker would add idle traffic and complicate authority changes.

## Risks / Trade-offs

An unsupported listener can miss changes until normal refresh. Explicit listings remain possible. Watch for premature EOF, mismatched IDs, old responses after reconnect and invalid filters. Keep active requests cancellable and release transport ownership only after listener cleanup.

## Integration contract

Use the MCP [subscription pattern](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/subscriptions), [caching hints](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/caching), [stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) and [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http) contracts. Subscribe on the existing admitted endpoint with the ordinary version and identity. Each message must match the active subscription. Disconnect closes only that listener. Request-specific progress and input remain separate.
