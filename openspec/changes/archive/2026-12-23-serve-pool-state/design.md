# Design

## Context

The CLI already retains a reviewed workspace root, permission store and a choice of project. The connector owns MCP on the client side. A separate server transport can reuse the client's version inventory while keeping transport details out of actors and the memory service.

## Goals / Non-Goals

**Goals**

Support handshake and self-describing clients with a single permission boundary. Expose only the public roster, using the current configuration and pool. Prove startup, denial and termination against the binary.

**Non-Goals**

No network listener, user approval over the untrusted channel, model calls, private state, resource serving or advertising incomplete tools.

## Decisions

1. Bind the initial request to either an initialized connection or individually versioned requests. Assuming a latest version for an unversioned call would skip negotiation. Read bounded UTF-8 lines, reject malformed envelopes and keep diagnostic output off stdout.
2. Use the common typed action selector, workspace binding and permission service. A separate ACL would omit deny precedence, saved grants or the reviewed manifest. Filter discovery and authorize execution separately. Do not construct a provider or open the store before authorization.
3. Open existing project state only for the request. If absent, project the declared seeds without creating a session. An ordinary harness launch could add a revision or invoke providers. Keep the public shape explicit and independently bounded.
4. Separate framing, cancellation and the handler. Keep one admitted tool call at a time, with bounded input and response handling so a blocked call cannot prevent disconnect, a cancellation notice or shutdown. Reject excessive concurrency without dispatch.

## Risks / Trade-offs

- Client identifiers and arguments are untrusted. Constrain argument shape, reject extra authority fields and omit private error chains from protocol responses.
- Version confusion can accidentally start a handshake on a stateless client. Require per-request metadata, typed errors for unsupported versions and a discovery response shaped for the selected revision.
- A stale project handle can direct a lookup elsewhere. Revalidate the retained directory and use normal managed, checked memory ownership. Fail closed on unknown state.
- A large or damaged membership cannot justify partial private output. Bound identifiers, fields, counts and serialized results and emit a safe error on overflow.

## Migration Plan

Existing configurations keep their defaults. The new selector is opt-in and the command must be started explicitly. No stored data changes are needed.

## Open Questions

None.

## Integration contract

The interface is JSON-RPC 2.0 with newline framing on inherited stdin and stdout. Handshake clients use `initialize` and `notifications/initialized`. Stateless requests include a version and client capabilities in `params._meta`. Support `server/discover`, `tools/list`, `tools/call`, liveness and cancellation where applicable. Unknown versions receive error -32022 with requested and supported versions. Successful modern discovery and lists use private caching metadata, and complete results include their outcome type. Keep both human-readable MCP content and structured data for tool calls. Describe all inputs with closed object schemas. Test with subprocess pipes and independent fixture envelopes, including malformed calls, permission outcomes and termination.

References include the [versioning rules](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning), [stdio transport](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio), [current schema](https://modelcontextprotocol.io/specification/2026-07-28/schema) and [earlier lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle).

## Operational surface

Run the normal Kuru executable as a child of a local MCP client on a supported host. One stdio connection belongs to that process. It opens no listening socket and requires no deployment service, separate executable or new secret. Use the existing reviewed project and bundled database when inspecting existing memory. Terminate with EOF or a local stop signal. Enforce one active operation, finite queues and a maximum line size.
