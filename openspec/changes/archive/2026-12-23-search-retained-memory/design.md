# Design

## Context

The messages table already carries global sequence numbers and typed origin information. Actor layout can change between revisions. Public turns and their hook rewrites have independent provenance, current context summaries use cursors, and a project can be restored under a new physical identity.

## Goals / Non-Goals

Keep matching behind one owner read for local and attached clients. Keep ordinary startup, appends and prompt assembly independent of index maintenance. No automated retrieval, provider indexing, embedding model or search over unselected parent stores.

## Decisions

1. Walk the selected revision in bounded batches and keep up to the existing session row bound of best matches across the entire scan. A recent-window search would miss old decisions. A second persistent text index would duplicate private material and require coordinated updates on undo and restore.
2. Select eligible namespaces before reading words and check item metadata before opening each marked payload. A client-side filter could disclose wording or result counts through excerpts and truncation. Derive actor scopes from the existing checked grant. Keep personal requests separate and opt-in.
3. Use existing stable sources and bind continuation to the physical and historical store, requester, filters, ordering, query and revision. Revalidate eligibility on every operation. An unqualified offset or a pinned read of withdrawn text would violate this contract.
4. Keep a selected source and the actor's live search page outside ordinary receipts. Reuse the command registry, inspection panel and grant checks. A second agent browsing service would duplicate admission, cancellation and privacy logic.

## Integration contract

The embedded owner handles a bounded private read. Service progress follows completed scan work. The caller can end the read without introducing a mutation receipt. A test-only authenticated-encryption fixture exercises the same matching operation with opened text. No external service receives the query. The existing pre-tool hook can inspect or rewrite the request under the user's explicit workspace trust.

## Operational surface

The person can request project search, choose filters, sort, advance and inspect a source using the CLI or terminal. A separate personal selector remains usable without provider configuration. A part can search only from an eligible turn. Results identify their source and are untrusted data. Explain visible limits, tool opt-in, changed-source refusals and the effect of forget, export, restore and purge in both documentation sets.

## Risks / Trade-offs

- [Broad queries] → bound retained hits, page bytes and input, report truncation and count only eligible rows.
- [Slow scans] → report actual progress, avoid holding a writer during the read and stop on cancellation or a stalled request.
- [Private source replay] → verify live access and the selected source, including rewrites and the approved recipient, before exposing continued results.
