# Tasks

## 1. Proposed merge contract

- [x] 1.1 Align release_workflow.rs with the current HEAD, second-parent and first-parent checks.
- [x] 1.2 Run the release_workflow and repo_validation tests together with the tooling checks.

## Evidence

Job 158151415198 failed on the obsolete equality with the named base. The package-owned delivery test task passed 505 tests with two existing ignored cases on macOS, including all 41 release workflow tests and 29 repository validation tests. The task provided the scoped release test tools missing from a direct Cargo invocation. Delivery Clippy, tooling and format checks passed.
