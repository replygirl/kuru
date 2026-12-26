# Design

## Context

The memory facade already validates the session and project, resolves a worker identity and reads its bounded checked transcript at an explicit revision. The terminal owns a separate inspection overlay. Session commands can access existing stores and publish through private file staging.

## Goals / Non-Goals

Reuse these three boundaries. Do not create a second transcript, selectable model context, new account destination, persistence format or cleanup mechanism. Inspection is read-only and deliberate private export remains separate from session export.

## Decisions

- Keep an opaque read cut with one bounded page of worker metadata. Opening one row uses that cut and the selected identity. Requerying the latest view would mix different revisions under concurrency, and retaining every transcript would make list cost depend on all worker tool output.
- Use the existing private inspection overlay and its navigation keys. A normal command report would insert private text into the local conversation.
- List metadata through the existing read-only session command path. Select a private JSON export with a separate command and required output path. An extra flag on ordinary session export could accidentally widen a familiar export, and printing to standard output would expose private text to terminal history.
- Publish through the checked, no-replace staging path. A direct file write could expose partial contents or overwrite an unrelated destination.

## Risks / Trade-offs

- [Stale or replaced panel] → Carry the exact selection, drop its view on replacement and treat expired reads as unavailable.
- [Private text in the terminal] → Render user-facing text through safe presentation, keep it out of reports, navigation labels and diagnostics, and exercise close and reopen with distinct sentinels.
- [Removed session] → Resolve the retained private identity without recreating a session, starting a turn or changing its listing status.

## Operational surface

No new service or deployment. The private export is readable JSON outside the project store. The owner chooses and protects its destination.

## Integration contract

The checked main project and retained per-session worker namespace are authoritative. Use the existing revision view, explicit startup checks, bounded read API and file publication primitive. Keep public turn and session export formats unchanged.

## Interaction

`/workers` opens a list. The existing inspection actions select, move, read more and return. An empty or failed selection explains its state. Exiting restores the ordinary conversation. The CLI prints identities and outcomes only until a specific output file is requested.
