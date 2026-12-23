# Tasks

## 1. Observe the owned engine

- [x] 1.1 Observe exact child milestones and bounded probe progress on its own open. Verify using controlled time, real pinned Dolt and cancellation fixtures.
- [x] 1.2 Observe retained shutdown and log drainage through EOF. Test progress, stalls and the existing supervisor lifecycle.

## 2. Drain each pool

- [x] 2.1 Renew only the closed pool whose remaining count falls, preserving immediate group fencing and the post-reap check. Verify with controlled clocks and real branch retirement.

## 3. Integration

- [x] 3.1 Update shutdown documentation, check the affected crate and docs, record outcomes and validate the contracts before archive.
