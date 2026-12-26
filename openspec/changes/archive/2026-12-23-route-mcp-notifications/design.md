# Design

## Context

The stdio client owns its process on an independent worker. The HTTP client streams each response under a checked endpoint and can resume a partial response from its SSE cursor. Both dispatch one operation per alias. Tool cards already have a nonblocking latest-preview handle.

## Goals / Non-Goals

Keep request state local to each exchange, and render a small, observable indication while work runs. Preserve the existing result boundary. Do not advertise unrelated client capabilities or add a standing HTTP stream in this step.

## Decisions

Keep one stdio reader on the owner worker, with its incomplete frame in the session across command selection. This avoids another task, competing readers and partial frame loss. Poll for idle messages after initialization and answer ping and unsupported calls on the same checked pipe.

Bind the progress token to the active request. Both transports use a common progress parser. Reject stale and decreasing samples. Only numeric fields enter the transient preview. Server-authored status text might contain credentials, controls or instructions.

Use the existing latest-value notification handle since an event queue could force a slow terminal to throttle pipe drainage. No tool result, history entry or model-visible status records the preview.

## Risks / Trade-offs

Unrelated traffic could let a stalled call run indefinitely. Retain bounded response and unrelated-message checks and test actual I/O inactivity. Preserve existing HTTP cursor and request byte limits. A terminal may coalesce several reports and skip intermediate values.

## Integration contract

For the four existing MCP revisions, send `_meta.progressToken` on `tools/call` and route `notifications/progress` to its pending operation. Keep unsupported client requests, including sampling, behind method-not-found responses. No retry of a tool mutation. Protocol details stay in the connector.

## Operational surface

No credentials, ports or local setup are added. Local tests launch a controlled stdio peer and loopback HTTP fixtures. A real terminal waits for a progress frame before the fixture releases the result. The completed tool response remains authoritative.
