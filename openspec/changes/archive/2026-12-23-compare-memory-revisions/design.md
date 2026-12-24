# Design

## Context

Dolt already preserves immutable main commits, retained candidate refs and historical layouts. Kuru's message addresses survive a physical move. A useful comparison needs those same identities for both revisions and a strict separation between durable notes and other records.

## Goals / Non-Goals

Support a read-only CLI and typed memory service comparison for current record kinds. Keep operator output outside actor APIs. Defer origin lookup, compensating writes, the terminal panel and future record codecs until their own changes.

## Decisions

- Accept exact main hashes or retained branch, base and head triples. Check ancestry against main and require a still-open matching candidate before and after the immutable reads. Keep the write lock out of comparison work.
- Use the pinned engine's changed-row projection where possible. Validate hash literals against the existing canonical alphabet before composing SQL. Inspect each schema version and resolve each side's stored layout independently. Compare logical state members by identity and ignore version counters, journal entries and physical-only moves.
- Keep output sorted and grouped by mode and identity. Count filtered changes while streaming bounded metadata. Retain only the selected row and byte budget. Use conservative note excerpts only for recognized addresses on main. Omit body text for candidate comparisons, private histories and summaries.
- Reuse the current project preflight, read-only facade and typed authenticated service dispatch. A comparison is a read with no mutation handle or actor-facing capability.

## Risks / Trade-offs

Exact omission counts require visiting matching changes after the display window fills. Bound retained rows, individual values and encoded output independently. Use existing progress observation and refuse malformed historical records. A layout change should preserve logical notes even when the old and new history and note names swap.

## Operational surface

The CLI accepts two exact revisions, an optional identity in the selected mode and a row limit. Ordinary conversations do no extra work. Document the syntax, supported record types, omission counts, refusals, privacy and read-only behavior. Verify isolated bundled Dolt and the native executable without a provider.

## Integration contract

The private memory protocol adds a read operation with closed selectors, typed rows and refusals. The server validates both sides before selecting immutable commits. Pin the compiled request, reply and failure shapes and rerun without recording. Verify changed-row SQL against the packaged engine including its read-only role, candidate reads and a schema boundary. No new storage format or dependency is required.
