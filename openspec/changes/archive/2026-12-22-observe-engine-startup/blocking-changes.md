# Dependencies

## Blocked by

- [x] `memory-open-pool-startup-budget` — distinguishes opening and retained pools *(archived 2026-09-26)*
- [x] `progress-readiness-wait` — tracks the starter's observed progress window *(archived 2026-10-02)*
- [x] `memory-temporary-bootstrap-mismatch` — distinguishes a foreign listener from authenticated startup *(archived 2026-10-04)*
- [x] `memory-readiness-progress` — provides the open's shared advancing counter *(archived 2026-10-20)*

## Soft-blocked by

None.

## Siblings

Service operation deadlines and post-open SQL mutation budgets have separate
ownership. This change covers the supervisor and the store opening it serves.
