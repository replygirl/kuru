# Design

## Context

Inspection already verifies a directory tree and pins the exact existing
store. A live actor has a request-specific visibility grant. The app alone
can change a person's private destination choices. Only the connector can
bind them to the request it will actually send.

## Goals / Non-Goals

Use those boundaries for the parent-memory requirements. No new database
operation, persistent copy of parent records, search index or repository
setting. Independent identity memory stays outside this change.

## Decisions

- Stage bounded notes, shared entries and summaries with their origins at
  a checked committed revision. A reader kept during inference would delay
  parent maintenance. Separate opens per actor could mix revisions or
  repeatedly start a local engine.
- Derive source permissions from the actor grants and verify again on
  projection. Reading full transcripts and filtering text afterwards
  would expose private history to a second project.
- Bind the approved context to the provider destination through dispatch.
  Model names and environment variable names cannot identify a recipient.
  Reuse private store-specific choices. A project-level switch would let
  one approval cover every parent and account.
- Admit inherited rows after estimating local compaction need. Running
  compaction on optional parent content could rewrite a local conversation
  because an ancestor's notes grew.

## Integration contract

Inspect the retained project, private settings, active provider and exact
store instances. Use a read-only committed view, match the parent's
published layout against allowed mode sources, verify its revision and
close even on failure. Never expose the store or its credentials to the
actor. The connector retains its own credential checks through dispatch.
Use one admission per ordinary turn or dream operation.

## Operational surface

The fixed inspection command remains independent of configured providers.
In a session, `/parents` shows the numbered sources, destination and
whether each is eligible. Explicit approval uses the inspected number.
Recheck the selection before accepting it. Keep a brief status and name
unavailable sources without adding messages to actor history. Headless
diagnostics use stderr.

## Risks / Trade-offs

- [Changing store] → Drop a view that crosses a revision or identity
  change and report the omission. Refresh at the next turn.
- [Revoked or changed login] → Reject a stale inspection and prevent
  sending approved rows through a replacement login.
- [Many large sources] → Read bounded windows, count skipped rows and
  preserve local context and the normal empty-tree projection.
