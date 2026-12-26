# Tasks

## 1. Select receiver callers

- [x] 1.1 Trace direct edits to shared receiver names and replay the memory diff to check which tests are selected.
- [x] 1.2 Exercise the actual Git selection path with forwarding methods and verify an unrelated test stays out and ambiguous constructors keep their fallback.
- [x] 1.3 Describe the selection rule and verify docs and repository tooling checks.

## Local evidence

Replaying `pr-impact.sh 0d957a73 c70374da packages/kuru-memory` on macOS found zero filters before this change and 23 after it. The previous job had run the complete package. No new hosted timing was measured.

The Git-backed `pr_filters_keep_changed_tests_and_fall_back_without_swallowing_failures` test passed for the edited receiver, its forwarding caller, the unrelated test exclusion and the associated-function fallback. `mise run lint:tooling` and `mise run docs:check` passed.
