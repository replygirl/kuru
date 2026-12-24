# Design

## Context

Both protocol forms share a closed dispatch table and one cancellable in-flight operation. The command currently needs no inference. Ordinary headless conversations already acquire a workspace, a native session driver and owned runtime resources.

## Goals / Non-Goals

Keep the transport independent of the runtime. Preserve the read-only path for discovery and membership. A single process is a client of the memory service. It cannot answer terminal prompts, attach to live sessions or become a new storage owner protocol.

## Decisions

- Extend the typed selector and authorize the exact validated call with the same evaluator as `pool_state`. Sharing an outbound tool grant could let a client invoke a different operation.
- Reuse the headless session launch and controlled turn boundaries. A direct provider call would bypass part selection, hooks, limits and durable cancellation. Check the actor-capable command's full applicable workspace authority before use. No provider opens just for membership.
- Generate opaque IDs under a served session namespace and verify workspace and current catalog on continuation. A client identity is self-asserted. It cannot supply a trustworthy owner binding. Reusing the terminal's current conversation would expose unrelated context.
- Drive the existing turn cancellation token and await settlement. Dropping the future at EOF would leave an uncertain journal entry and possibly an owned child. Keep failures private and project only typed public fields shared with the runtime. The full event list contains private material.
- Hold project startup and data handles through cleanup. Honor the ordinary legacy migration and maintenance boundary. Reuse bounded transport frames and keep activity on stderr.

## Risks / Trade-offs

A call can perform real work before a lost reply. The handler never replays automatically. A stalled cleanup delays the next call, preserving the original lease and allowing the journal to settle. The command can now run actor tools, so trust inspection includes their applicable claims on server startup.

## Integration contract

Both handshake and per-request clients invoke `tools/call` with a name and a closed arguments object. A required nonblank prompt is bounded like a headless turn. The optional session and part select existing identities. Clients cannot supply a rule, credential, root, provider override or a terminal action. Reuse the [current MCP schema](https://modelcontextprotocol.io/specification/2026-07-28/schema) and [earlier lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). Exercise the released command shape with actual child processes, including loss of the client. No background server or installer change is required.

## Operational surface

The MCP client starts the installed target-native Kuru executable directly on the same host with stdin and stdout pipes. There is no bind address, network listener, container or extra daemon to deploy. Each process admits one outstanding tool operation. An allowed question uses the selected ordinary provider's existing authentication, including API-key environment variables where applicable. Discovery and pool inspection need no provider credentials. Keep stderr separate from protocol output. Closing the input or signaling termination settles existing work. Native process fixtures use isolated fake providers and temporary state on each supported OS.
