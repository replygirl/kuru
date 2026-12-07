# Tasks

## 1. Deterministic process group fixture

- [x] 1.1 Synchronize and hold the root in `packages/kuru-delivery/src/coverage.rs` while retaining the existing signal, timeout, group settlement and reap assertions; verify with the targeted Unix unit test.
- [x] 1.2 Verify the change and its cospec artifacts using the relevant formatting and strict validation checks; record observed outcomes.

Observed on macOS arm64: `mise exec -- cargo test -p kuru-delivery --features tooling --lib --locked unix_group_observes_presence_only_after_reaping_its_root` passed; pinned rustfmt check and strict cospec validation passed. CI confirmation remains pending.
