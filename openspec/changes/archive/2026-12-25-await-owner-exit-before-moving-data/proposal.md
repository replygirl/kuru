# Proposal

## Why

`native_memory_backup_restores_offline_and_resumes_a_remapped_session` moves its whole data root as soon as the memory owner's lock is free. That lock covers the store, not the root. `ServiceLock::release` unlocks the lock file and then closes it, and the file lies under the root. Between those two operations a waiter can reach the rename while the owner still has the file open, and Windows refuses to rename a directory while anything below it is open. The product's own directory moves stay inside the store, where the owner keeps nothing open once its lock is free.

This removes a latent window. No run has been seen to fail because of it. It was found while investigating an "Access is denied" failure of the same test in #437, which has a different cause: a publication lock added on that branch stays open after a local store closes.

## What Changes

- `apps/kuru-tui/tests/cli.rs`: for each of the two groups of source commands, start an owner whose process handle the test keeps, run the commands through it, and wait for that process to exit. Both have exited before the move. The rename names itself if it fails. All assertions stay.
- `packages/kuru-memory/src/service.rs`: a test holds an owner lock in the state between its unlock and its close. The store can move. On Windows the data root is refused with error 5 until the lock closes.
- `packages/kuru-memory/src/test_support.rs` and `docs/development.md`: say what the owner lock covers and which signal a test needs before it moves a data root.

## Impact

Tests and contributor documentation only. In the source half of the backup test, commands attach to an owner the test started instead of starting their own. In the restored half they still start their own, including for a second backup.
