# Design

## Context

The existing immutable state read cut retains a checked Dolt revision and a dedicated attachment. A public transcript page already validates the settled chain and caches a bounded proof. Both can serve a complete session traversal.

## Goals / Non-Goals

Keep driver claims, ownership, receipts, cursor bounds and atomic publication. Avoid retaining the writer while a person browses. Exclude private memory branching, generated titles and unrelated timeouts.

## Decisions

- Reuse the existing selected read cut. The owner admits typed session reads against its retained revision. A client-provided hash alone cannot grant access to a candidate. Repeated current-state comparisons can starve readers when unrelated sessions keep writing.
- Keep presence separate and advisory. Driver acquisition and fork publication still check the current catalog. The read snapshot cannot grant a stale write.
- Inspect predecessor progress at completed lookups. Renew silence detection at those advances and retain the exact receipt boundary. Raising a total timeout would still reject a long enough chain.
- Reuse one picker and its draft preservation, using exact identities for commands and bounded single-line text only for display. A fork with no chosen label takes a source-derived name.

## Risks / Trade-offs

- Retaining a page can keep an attachment alive. Release a traversal on completion, picker exit or disconnect.
- A corrupted cycle could appear to make progress. Refuse repeated predecessor chains and malformed identities.
- Concurrent activity can change a selection. Preserve the existing current-generation and driver checks at mutation time.

## Operational surface

The existing terminal and CLI issue local operations on supported Unix and Windows hosts. A traversal retains one private memory attachment with the existing connection and frame limits. No public listener, secret, hosted service or distribution change is required.

## Integration contract

Only the memory owner resolves a read handle. It uses the existing selected project, immutable Dolt pool, typed session identifiers and checked cursors. The service protocol minor and contract fixture advance together. Fresh driver claims continue to use live catalog generation checks.
