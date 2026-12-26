## Context

Record locks protect short access transactions and longer receiver leases. Unix descriptor duplication can extend the underlying lock until the final duplicate closes.

## Decisions

Keep the same checked nonblocking lock and the same scope. Retain the platform FileLock as the owner and borrow the file for pathname verification. Retain a scheduled dispatch lease through its last attempt using the existing shared holder.

## Integration contract

The service, access, live receiver, registration and dispatch record names remain unchanged. A status probe still uses its own read of the lock. No actor, provider, network or store interface changes. The regression uses an isolated private gateway directory without any account.
