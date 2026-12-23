# Tasks

## 1. Native cancellation

- [x] 1.1 Pair the two cancellation fixtures in `packages/kuru-memory/src/provision/native_tests.rs` and require cancellation, no publication, immediate removal of the released stage and its container, no retention diagnostic and reacquisition of the same cache lock.
- [x] 1.2 Verify formatting, Windows target lint and affected selection, then check the unheld and held outcomes on native Windows CI before merging.

## Evidence

Formatting and the memory package's Windows target lint passed on macOS. The staged diff selected both native cancellation tests among eight filters on the existing three-host plan. Native execution requires Windows and is a pre-merge check on this PR. No local Windows pass is claimed.
