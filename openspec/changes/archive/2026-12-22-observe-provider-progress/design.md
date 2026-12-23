# Design

## Context

The outer catalog and completion clocks cover multiple independent sends, provider-mandated pacing, refresh and partial diagnostic reads. A second timer in the actor only observes semantic stream events. A canary adds its own cap to the entire exchange.

## Goals / Non-Goals

**Goals:** Keep requests cancellable while honoring explicit provider rejections, startup silence, bounded reads and exact retry counts.

**Non-Goals:** Changing account selection, response replayability, SSE success semantics, browser login or tool behavior.

## Decisions

- Renew only on a completed transport step or a nonempty fragment. Keep each HTTP header wait and the diagnostic, catalog and stream body checks distinct. A larger whole-operation budget would still discard valid results.
- Retain explicit provider send and rotation counts. Only the existing rejected 429, 500 and 503 rules can schedule a retry. Use a checked monotonic wake time without a separate sleep allowance. An unrepresentable minimum remains terminal.
- Notify the actor privately about pre-stream progress and scheduled waits. Do not synthesize output or account retries as model tokens. An uncooperative provider still fails when silent. Permit cancellation throughout the wait.
- Refresh authorization remains finite, starts when the caller grants it, and cannot be extended by a worker. Accepted refreshes retain their existing owner and recovery rules.

## Risks / Trade-offs

- A large server minimum may leave a caller waiting. The user can cancel. Responses, retry attempts and diagnostic bytes remain bounded.
- A secret can appear in an error body. Preserve fixed redacted diagnostics, statuses and the positive quota veto before replay.

## Operational surface

Existing CLI, terminal and optional subscription canary use the existing local credential or environment route. No listener, deployment, credential import or runtime tool changes.

## Integration contract

Responses and direct ChatGPT use separate routes and retain the selected account through one replayable request. The fixture uses only loopback HTTP and isolated test credentials. Retry timing is advisory for eligible rejected requests and never establishes whether an ambiguous provider or refresh POST was accepted. Successful streams keep existing semantic validation and silence detection.
