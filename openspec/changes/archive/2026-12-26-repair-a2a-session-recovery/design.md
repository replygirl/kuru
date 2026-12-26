# Design

## Context

The driver's in-process abort marker disappears on restart. A listener can also keep an old attachment after a checked memory-owner replacement. The sender charges a full replacement preview on every delta to its cumulative transport budget. The listener derives the advertised endpoint only from its private bind address.

## Decisions

Under the existing turn guard and driver claim, reconcile uncertain writes and prove the selected binding before settling any abandoned public node. If a binding reply and the owner both disappear, require the exact staged session write on the checked successor with the same generation and context. Refresh task reads from that store before announcing admission. Keep each read on one immutable cut.

Retain only bounded output and discard validated working previews. A bound transport failure can use the existing finite lookup path. The second stop signal wakes blocked TCP writes. Writable peers still receive their terminal response and the listener still joins all workers.

## Operational surface

`kuru serve` keeps its authenticated loopback listener and one worker at a time on every platform. Operators may publish the approved HTTPS gateway address. No new listener or secret is required. Tests use local loopback, synthetic tokens, bundled Dolt and isolated project data.

## Integration contract

A2A 1.0 JSON-RPC and SSE keep the original task ID, context, endpoint and alias. Discovery still has to match the configured URL exactly. A progress event cannot settle a task, and a recovery attempt cannot issue another send.

## Risks / Trade-offs

Never settle an ambiguous, foreign or contradictory pending node. Keep individual event, artifact, result and transport framing budgets. Ignore request headers when constructing the public URL. A second stop signal must allow workers to settle even if a response is backpressured.
