# Design

## Context

One checked-out session belongs to the selected harness and the private memory service enforces that ownership. The headless encoder already limits public event fields. The memory socket is exclusively a storage protocol.

## Goals / Non-Goals

Introduce read-only observation and host lifetime with one submitting client. Follow with shared queue and cancellation, delegated answers, lifecycle operations and the terminal client in separate changes. Keep federation, MCP, tools and actor selection independent.

## Decisions

- Run one host per checked-out session. The initial client uses standard input and output. An attach command relays the same method envelopes to an authenticated private connection. Restarting the engine per attachment would race the existing driver claim.
- Publish a generation-specific local address and fresh secret inside retained private directories. A checked relay sends proof inside the local connection before forwarding messages. Keep API negotiation distinct from the memory wire and reject unsupported versions before subscription.
- Use bounded fan-out with a sequence and current snapshot, separate from reliable method replies. Back-pressure on a single writer must never reach provider polling. Replaying an unbounded log would expose unnecessary history.
- Reuse the ordinary turn driver and public stream projection. Snapshot only checked, displayable conversation state. Keep attachment state independent of the engine lock during execution.

## Risks / Trade-offs

- A dead host can leave discovery data. Replace it only under exclusive ownership, and remove only this generation during cleanup. The next driver must never inherit a stale client's authority.
- An unresponsive writer or partial handshake could retain a host. Bound pending connections and writes and count only admitted clients.
- A client can retry after an uncertain disconnect. Reattach and observe before acting again. Never automatically retry a turn.

## Integration contract

JSON-RPC 2.0 envelopes, one bounded UTF-8 line per message, on standard streams and owner-only native IPC. A supported version handshake identifies the session and connection. Snapshot, detach, event and loss messages are common to both paths. Only the initial client can submit at this stage. Errors omit implementation paths, secrets and private prompt inputs.

## Operational surface

Use the existing Unix private socket or Windows private pipe with the local account's checked state directory. No network binding, container service, global daemon or release asset is added. Standard Kuru builds on supported native targets use the same protocol version. Use a generated per-host credential and a fixed cap on live connections. No operator secret is needed.
