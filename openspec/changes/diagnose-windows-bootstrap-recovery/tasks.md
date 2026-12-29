# Tasks

## 1. Make failures observable

- [ ] 1.1 Add the held-destination regression, include the saved move error in the visible installer message and document it. Verify the real rejection fails the diagnostic assertion before and passes after while preserving the old file.
- [ ] 1.2 Drain the native checkpoint child's diagnostics and check its cleanup. Verify a deliberately failed launch reports the real error before readiness.
- [ ] 1.3 Bound the execution marker read to its suffix and verify the native execution and non-execution controls.

## 2. Native acceptance

- [ ] 2.1 Run repeated ARM64 large-image recovery, inspect any failures, and verify the existing publication and rollback guarantees.
- [ ] 2.2 Remove any temporary PR diagnostics, check workflow parity with main and run formatting, package tests and Windows lint.
