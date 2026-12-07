# Proposal

## Why

The Linux ARM readiness regression can read a coalesced progress count for `CreatingDatabase`, then block the Tokio worker that would publish progress while the test holds the first supervisor spawn. PR 280 run 47761711608 observed no newer count, while the identical memory source passed on main in run 47761277273.

## What Changes

- In the managed owner regression, hold template creation at `copy-end` and sample the published `OpeningDatabase` count before that milestone increments it. Release that hold, then verify another count reaches the starter before the stall at the first `supervisor-spawned` event.
- Allow the test-only Unix timeline hold to give up its multithreaded Tokio worker while waiting on the release FIFO. Verify the owner can publish progress with one Tokio worker and preserve the existing bounded teardown and stall criteria.

## Impact

The affected surfaces are the Unix test fixtures in `kuru-memory` and this change record.
