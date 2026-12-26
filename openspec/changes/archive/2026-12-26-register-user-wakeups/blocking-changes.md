# Dependencies

## Blocked by

- [x] `native-platform` — checked files, private publication and owned command handles *(archived 2026-09-10)*
- [x] `unix-spawn-pipe-inheritance` — one lock for owned Unix commands *(archived 2026-10-03)*

## Soft-blocked by

None.

## Scope

The concurrent scheduled turn work changes permission, history and safety behavior. This platform primitive consumes none of those APIs and knows nothing about turn delivery.
