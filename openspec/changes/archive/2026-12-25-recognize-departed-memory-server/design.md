# Design

## Context

`live_endpoint` connects to the published port once and drops that connection. It then logs in through a pool with one connection and repeats the identity queries on that pool. If the server stops after the first connection, the pool opens another one and is refused. SQLx 0.9.0 retries a refused connection until the acquire timeout ("assumed to be the system starting up", `sqlx-core/src/pool/inner.rs`) and returns `PoolTimedOut`.

An endpoint is published only after its server is ready, and the server listens there until it stops. For this port, a refused connection means that the server has gone.

## Goals / Non-Goals

**Goals:** Tell a server that has left from one that is slow, wherever in the check it leaves.

**Non-Goals:** Longer waits, more attempts, a different first check, or any new authority over a process, port or lock.

## Decisions

- **Ask the port again after a loss.** Only a refusal counts. Silence, a new connection or any other error keeps the original failure.
- **Keep every answer from a server terminal.** A rejected login, a wrong directory or identity, or a database error is still returned, even if that server stops afterwards.
- **Keep the pool.** It also rides out a full connection limit on a live server. Replacing it with a single connection would lose that.
- **Leave ownership to the lifecycle lease.** The replacement server starts only after the lease is free, which happens after the old server has been reaped.

## Risks / Trade-offs

- When a server leaves during the check, SQLx still uses its two seconds before Kuru asks the port. The next command is slower in that rare case instead of failing.
- Another program can take the port in between. It then answers or stays silent, and the open fails as before.
