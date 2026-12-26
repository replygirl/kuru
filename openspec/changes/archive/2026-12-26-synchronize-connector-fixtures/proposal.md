# Proposal

## Why

Plain TCP fixtures assert a successful second close after the peer is free to disconnect. The startup test waits out an arbitrary socket hold and the MCP logout case polls after the lease already serializes deletion.

## What Changes

- Release the provider's stalled response when the client finishes. Close the accepted connection to exercise ambiguous disconnect without requiring a second successful shutdown.
- Close the logout fixture after the verified write.
- Reacquire the exact MCP account lease once and inspect its credential after cancellation.

## Impact

Only the connector tests in providers.rs, auth/tests/logout.rs and mcp.rs change. They retain bounded waits, the transport and revocation assertions and isolated test stores.
