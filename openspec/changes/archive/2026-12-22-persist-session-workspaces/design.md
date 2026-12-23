# Design

## Context

The catalog predates worktree sharing. Existing owners exchange full typed
catalog rows when checking a driver against the selected generation.

## Goals / Non-Goals

Keep origin validation and persistence within existing project and catalog
boundaries. Project selection, display and runtime activation follow separately.

## Decisions

- Add one nullable field to the existing table. A second table would need an
  extra join and coordinated writes on every creation and fork.
- Keep v1 rows and add a checked v2 row format. A blanket backfill would
  claim knowledge of a historical directory's native identity that we lack.
- Send typed historical metadata. Resolving a path supplied by a saved row
  would give the catalog a role in filesystem authority that belongs to
  fresh native verification and workspace trust.
- Use the existing receipt-bearing operation. A follow-up update after
  creation would leave a crash window and a second revision.

## Integration contract

Schema 11 follows the existing isolated migration and publication protocol.
Old revisions retain their original SQL shape. Protocol 2.6 carries the origin
on typed create and fork operations and exact catalog values. Reject an older
peer through the existing owner compatibility checks. Preserve generation,
selection and outcome recovery semantics.

## Risks / Trade-offs

- [Malformed or inconsistent origin] → Bound the native representation, check
  format and presence together and reject a changed workspace before dispatch.
- [Historical export sees a missing column] → Select according to the pinned
  revision's schema and exercise both sides of the upgrade in real Dolt.
