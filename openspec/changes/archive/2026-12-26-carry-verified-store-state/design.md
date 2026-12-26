# Design

## Context

The store publishes complete receipt identities around each write while holding a single asynchronous writer guard. Short synchronous lock sections publish one optional value. Readers use private proof caches bound to the retained branch, scope and revision.

## Goals / Non-Goals

Carry already established values through store operations. Preserve the same write ordering, checked historical selection, proof validation, page sizes, formats and schema. Do not add queries or new retry loops.

## Decisions

- Recover whole-value slots only after auditing every mutation. The pending receipt is published before issuing a write and retired only on exact settlement. Dropping a poisoned slot could otherwise allow a second write before the first is known.
- Carry selected cursor anchors and split values. A missing continuation boundary must keep the operation from returning a misleading partial page. A fabricated zero or duplicate cursor risks a repeated page.
- Resolve database-controlled failures through existing result types. Keep local reasoning at infallible owner borrows. A second session opened on a failed proof would lose the original operation identity.
- Keep digest encoding byte for byte, including length prefixes and field order. Verify through the unchanged registered migration tests. A regenerated digest would hide an accidental protocol change.

## Risks / Trade-offs

- [Lost operation] → Exercise exact committed and absent outcomes through real writes and guard interruption.
- [Misleading page or receipt] → Exercise cut, cursor and migration refusal and reuse the checked range before indexing.
- [Historic data] → Preserve the existing plain and protected value codecs and their compatibility tests.

## Seam ownership

The store writer retains pending operations. A candidate retains only a proven promoted result. The usage ledger owns its validated hash. The checked reader owns public transcript proofs. The session and migration builders own derived page boundaries and version-specific rows. There is no migration step.
