# Tasks

## 1. Preserve recovery evidence

- [x] 1.1 Separate the scenario from closing the memory owner and keep all its assertions.
- [x] 1.2 Verify both the authored recovery and checked cleanup in the managed fixture.

## Observed checks

With checked closure in place, the scenario failed at the original active-roster assertion after undo. The managed fixture closed cleanly. After correcting the standing match in `restore-standing-after-authored-edits`, the same case and all 23 related cases passed without a teardown failure.
