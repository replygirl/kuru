# Dependencies

## Blocked by

- [x] `memory-migration-publication-records` — committed migration receipts *(archived 2026-10-01)*
- [x] `usage-ledger-bound-validation` — validated usage metadata *(archived 2026-10-01)*
- [x] `reconcile-dream-candidates` — candidate reconciliation and promotion authority *(archived 2026-10-05)*
- [x] `address-stored-messages` — scoped message page cursors *(archived 2026-12-22)*
- [x] `replay-sealed-history` — historical value interpretation *(archived 2026-12-23)*

## Soft-blocked by

None.

## Siblings

The lifecycle review owns startup locks and server handoff in the same store module. This review starts with an acquired store and makes no change to those paths.
