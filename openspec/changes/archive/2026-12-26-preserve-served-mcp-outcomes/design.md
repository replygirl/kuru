# Design

## Context

Serving the three MCP tools crosses the JSON-RPC boundary, opens a project and sometimes commits a turn. A failure at each stage has different consequences. The client must never get private diagnostics.

## Goals / Non-Goals

Preserve committed public answers, operator feedback, write provenance and liveness. Keep the current tools, permission selectors, session ownership and wire shapes.

## Decisions

- Report a bounded local reason separately from the generic client error. Restrict diagnostics to safe local categories so a request cannot put arbitrary text in stderr.
- Await cleanup on every path. Preserve a successful turn through shutdown diagnostics while continuing to refuse cancellation, mismatched identities and failed execution.
- Detect legacy data before returning a cold public roster and attach project, session and mode to outside writes.
- Measure idle time during output. Keep a single writer and the existing reply byte limit. A slow reader can progress, and a reader that stops still has a deadline.

## Integration contract

The platform owns blocking pipe I/O. Connectors own MCP framing and deadlines. The CLI checks the project and store, and the runtime binds writes to the current mode. Use a local stdio client and synthetic tools with isolated project data. Session and JSON-RPC IDs keep their current meanings.

## Risks / Trade-offs

Repeated progress must never permit a second frame to interleave. The writer has one owner and awaits the final flush. Store and harness shutdown diagnostics must not suggest replay after a committed turn.
