# Design

## Context

A workspace path and a shared project path can differ. Ordinary read-only
opens require current schema. A native backup needs an authenticated SQL
owner and must preserve the original source identity.

## Goals / Non-Goals

Support the named operations in the proposal without introducing a second
session route, a recovery daemon or a conversion into shared project memory.

## Decisions

- Derive the old scope only from a revalidated linked workspace. Arbitrary
  hashes or a raw scope override could redirect maintenance to a live project.
- Use the existing startup lock and validated identity. Select the historical
  validator used for backup images. The normal writable path would upgrade or
  recover the old store before inspection.
- Keep backup ownership local to one call. Reusing the shared project's
  endpoint would bind the wrong identity. Never expose its writable handle.
- Deliver the notice through the existing session launch path. Repeating
  notices on every inspection would require writing through a read-only open.

## Integration contract

Reuse Git pairing and directory checks, startup and lifecycle exclusion,
the pinned engine and release schema registry, native backup validation,
and confirmed purge recovery. Revalidate the earlier scope and physical
instance at admission. Snapshot reads cannot select an ordinary driver.

## Operational surface

Show the selected directory on stderr and keep JSON or exported records on
stdout. The session notice gives an explicit inspection command. Failed
actions identify their refusal without redispatch or automatic restore.

## Risks / Trade-offs

- A damaged prior store could impede unrelated work. Keep discovery outside
  shared admission and preserve the prior directory on inspection failure.
- Current-only columns can break older listings. Exercise a prior released
  schema with the embedded engine and verify revisions before and after.
