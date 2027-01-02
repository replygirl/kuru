# Design

## Context

Unix advisory locks belong to an open file description. Between fork and exec, another thread's child can hold a duplicate of the descriptor. Closing the original alone leaves the installation busy until the duplicate closes.

## Decisions

Acquire the existing `HeldLock` immediately after `try_lock` succeeds. This covers identity verification failures and the full lifetime of the Unix transaction. A retry would leave the duration dependent on another process.

## Integration contract

The test duplicates the lock descriptor with `File::try_clone` and attempts acquisition through a fresh open of the real installation. The duplicate shares the original open file description, matching the relevant effect of inheritance without scheduling a second process.

## Risks / Trade-offs

Only successful acquisitions create a guard. A contender must still receive `Busy` while the owner lives. If explicit unlock fails, the existing guard retains close as its fallback.
