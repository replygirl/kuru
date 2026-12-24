# Design

## Context

The HTTP request queues for the harness. After admission an owned worker holds the harness until the turn settles, even if the caller loses its connection. The CLI owns the final shutdown of that harness.

## Goals / Non-Goals

Let a normal stop complete accepted turns and offer a deliberate second stop for cancellation. Retain the existing direct-message caller lifetime, turn journal, loopback binding and credential checks. Keep task APIs and changes to model policy outside this change.

## Decisions

Use one installed set of signal receivers for both stages. Announce readiness only after installation. Share separate signals for admission and accepted work. Race the former against body collection and queue acquisition, including a final check at admission. Close the listener through the HTTP server's graceful stop path. Race the latter against the accepted turn in its existing worker, which still awaits settlement after cancellation. The server waits for HTTP completion while retaining the second-signal listener, then the CLI acquires the harness and awaits shutdown even on a serve error.

## Risks / Trade-offs

Operating systems can coalesce repeated signals before they are delivered. Tests observe listener closure before sending the second signal. The runtime sets no elapsed grace deadline. Provider progress bounds and caller disconnects still apply, and cancellation cannot reverse work already sent.

## Integration contract

The public cards and authenticated JSON-RPC endpoints stay on the configured loopback listener. A queued request can receive the existing stopping error. An incomplete request can be rejected at HTTP level. Retry decisions remain subject to existing durable evidence. No service gains any project or process authority.

## Operational surface

Unix operators can send SIGINT, SIGTERM or SIGHUP. Windows consoles can send interrupt or process-group break. The readiness line is unchanged. A first signal drains and a second cancels. Both paths await release of the harness and its session claim.
