# Design

## Context

The ToolHost redacts and serializes producer output. The runtime currently cuts that serialization and separately prepares hook input. Only the provider adapter knows the mandatory size of a native continuation.

## Goals / Non-Goals

Use the existing proposal and settlement path. Preserve context selection, parser limits, terminal windows, turn budgets and all permission checks. No new disk store, configuration, re-execution or change to history compaction.

## Decisions

- Use the existing provider estimate for required continuation input once per proposal. Reserve output and divide the remaining space across all call IDs. A static per-call ceiling alone can overflow small requests.
- Let connectors describe their result shapes. Selections operate on whole lines, entries and redacted strings. Slicing serialized JSON can lose status or split markers.
- Keep redacted captures in bounded runtime memory. Scope retrieval to the active session and part. Return a page only to the live continuation and write a metadata receipt so repeated reads cannot reconstruct a capture in storage. Disk files would add path authority and cleanup.
- Include a direct peer reply in the call result. A separate message would bypass both sizing and redaction.

## Risks / Trade-offs

- Very small requests may lack room even for required metadata. The normal context gate stays authoritative.
- A line can exceed a page. Keep its offset stable and allow byte paging of the projected capture.
- Eviction limits how long a result can be recovered. Report unavailability and never replay an effect.

## Operational surface

Document producer limits, result sizing, cursor units, retention and what hooks, cards and later requests can see. The runtime tool follows ordinary call admission and accounting.

## Integration contract

ToolHost execution and transport errors keep their current boundaries. The connector's projected result is the sole recovery source. Post hooks observe bounded settlement under the original call ID. A recovery read exposes only page metadata to a hook. Provider adapters continue to own native continuation estimation and dispatch.
