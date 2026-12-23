# Tasks

## 1. Physical project identity

- [x] 1.1 Check the local and remote branches of `MemoryStore::store_instance` in `packages/kuru-memory/src/facade.rs` with matching and foreign scopes.
- [x] 1.2 Verify the real memory cases, formatting, lint and the changed-line selection on the pull request.

## Local evidence

The direct physical identity and managed two-client tests passed on the host.
The local store kept its physical identity across close and reopen. The two
clients reported the same instance as the checked attachment, and both paths
rejected a foreign scope. Memory lint and workspace formatting passed.
Running the actual selector from c6074ae9 to the staged tree picked both
tests. The previous diff produced no local match and fell back to the entire
owner. Windows and Linux verification is pending on the PR.
