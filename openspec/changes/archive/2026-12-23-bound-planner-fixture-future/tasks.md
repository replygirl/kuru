# Tasks

## 1. Real planner fixture

- [x] 1.1 Reproduce or measure stack pressure in repo_validation.rs and isolate process futures without increasing worker stacks.
- [x] 1.2 Verify the same exact-diff planner and filter regressions, repository validation, lint and formatting. Record the local and hosted evidence separately.

## Evidence

Ubuntu job 158763595812 aborted in the planner on the original PR. The isolated macOS test binary reproduced it with a 1 MiB test thread. After boxing the Git and planner futures, the same test at 1 MiB passed. The unoptimized arm64 test body's stack allocation fell from approximately 1.7 MiB to 60 KiB in the local build. Both real-Git regressions passed again under the ordinary delivery task with the default stack. Delivery lint, repository validation and formatting passed. Hosted verification of the revision follows on the PR.
