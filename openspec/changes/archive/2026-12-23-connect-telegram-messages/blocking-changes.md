# Dependencies

## Blocked by

- [x] `pair-gateway-accounts` — checked Telegram identity, incoming events, addresses and outgoing packet validation *(archived 2026-12-23)*

## Soft-blocked by

None.

## Siblings

Local credential administration, native storage, channel admission and guest authorization are separate changes. This package layer receives a credential and performs only explicit operations requested by its caller. The archived connection reuse policy informs the client setup. Existing provider and MCP clients must never receive Telegram credentials.
