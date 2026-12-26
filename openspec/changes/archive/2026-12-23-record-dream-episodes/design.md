# Design

## Context

Dream replies already use each owner's private context and candidate branch. Notes and ordinary history share the message table. A restored history can retain an older logical project address while new writes are attributed to the current project. Personal summaries additionally require coordinated publication.

## Goals / Non-Goals

Keep one bounded note per successful private reflection with new evidence. Preserve the four built-in request shapes and the existing treatment of plain, unproven summaries. Avoid rescanning transcripts, copying history into another store or replaying a dream. This change does not add a new prompt, a consolidation policy, a user profile or search.

## Decisions

- Add nullable source turn and derived metadata columns to messages through one ordered migration. The checked write path tags only private live history from a bound turn. Names, text and timestamps cannot prove a turn, so existing rows receive no invented attribution.
- Read only the first and last attributable rows after an owner and session cursor on the selected project candidate. Require the matching terminal primary turn. A dream records its source session and history address, mode, operation, time and both endpoints. Candidate inputs, compaction and unrelated histories cannot widen the interval.
- Keep the original note role and text projection. Place typed evidence beside the row, avoiding an extra actor request or a second summary in context. Advance a logical cursor separately from the summary's lifetime, so explicit removal cannot cause the next dream to claim the interval again.
- Preserve the existing paired publication protocol for personal notes. The project retains only progress and identity evidence for that history. A rejected or unproved candidate exposes neither the summary nor new coverage.
- Reuse checked message pages for earlier reads, with mode, owner, scope, view and revision bound into cursors. Use the current note removal and version browser for receipts and prior wording.

## Integration contract

Both local and private service paths must check view, writer, actor and session. Use request-scoped unit outcomes for candidate writes. Retain the canonical origin project independently of the restored history prefix. Keep prior schemas readable without the new columns, and validate the complete schema after the upgrade. A modified record's evidence must survive correction, comparison, revert and backup, and cannot authorize replacing a different source.

## Operational surface

Use the existing provider-free project and personal notes commands, with a bounded continuation to earlier rows, and existing explicit removal by sequence. The notes panel distinguishes episodes without putting private wording on the public transcript. No new credential, process, automatic removal or project authority is needed.

## Risks / Trade-offs

- [Claiming old or unrelated history] → Match the exact logical owner, session and checked turn. Keep old text unproven and test competing sessions and pending work.
- [Replaying a removed span] → The cursor advances on accepted publication and survives forgetting and membership undo.
- [Partial storage change] → Rehearse the ordered migration and test retained earlier shapes, exports and restored stores.
- [Context or performance regression] → Supply the same bounded text to the same authorized actor. Use indexed endpoints and exercise ordinary built-in fixtures.
