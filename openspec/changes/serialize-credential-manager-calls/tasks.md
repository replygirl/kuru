# Tasks

## 1. Show the defect

- [x] 1.1 Add a Windows test to `packages/kuru-platform/src/secret.rs` that changes different credentials from several threads, and verify a Windows CI job fails without the lock.

## 2. Keep native calls from overlapping

- [ ] 2.1 Add the per-user lock in `packages/kuru-platform/src/windows` and verify tests cover contention between threads and processes and an owner process that exits.
- [ ] 2.2 Make every native credential call in `secret.rs`, including the tests' own direct ones, hold the lock, and verify the test from 1.1 passes on Windows.
- [ ] 2.3 Document the behavior in `docs/protocols.md` and verify the docs checks pass. The archive commit follows this one.
