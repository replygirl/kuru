# Verification

## 1. PR selection [critical]

- [x] 1.1 @integration (agent) use real Git trees with representative Rust and non-Rust changes -> Isolated real Git trees exercised edited and adjacent tests, a new asynchronous test under an option-shaped multiline path, deletion, helper-only input, a shared lock, a missing ref and the existing move case. Both selection tests passed.
- [x] 1.2 @integration (agent) use real package tasks and verify failures and unmatched filters -> The actual core task ran three tests for 65b71464, two for 36cd8a47 and all 115 for the unfiltered run. The isolated runner returned exit 23 on failure and performed exactly one full fallback on a zero-case result.
- [~] 1.3 @runtime (agent) check the GitHub-hosted Ubuntu PR run -> defer: GitHub-hosted Ubuntu runs after the first push. The delivery edit selects its full owner. The next Rust-only PR will also exercise a focused runner invocation.

## 2. Static policy

- [x] 2.1 @equivalence (agent) run tooling, workflow and documentation checks -> Workflow and shell lint including the newly registered script, code format, delivery all-target Clippy, three workflow tests, documentation build and link/content checks passed locally.
