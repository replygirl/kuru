# Verification

## 1. Scoped exclusive ownership [critical]

- [x] 1.1 @regression (agent) Hold a Unix duplicate of the grant lock across the owner's drop -> on macOS the unmodified lock implementation reported “lock acquisition failed because the operation would block” on the first load after drop. After explicit unlock, the same duplicate was still open and the load returned the original grant.
- [x] 1.2 @integration (agent) Exercise failed over-capacity addition and private trust and grant tests -> 23 app tests passed, including grant_capacity_failure_preserves_the_previous_record, the live-holder refusals, workspace trust and both account destination tests. The original capacity test also passed in isolation before the fix, so only the duplicate regression deterministically reproduced the failure.
- [x] 1.3 @integration (agent) Hold the MCP cache lock across competing load and save then release it -> all six MCP catalog tests passed. Competing load and save each returned the existing busy error, the refused save left the cache empty, and a new save and load agreed while the old duplicate was still open.

- [x] 1.4 @integration (agent) Check failed name verification, a substituted lock name and process contention during publication -> all three filesystem tests passed. A competing handle returned WouldBlock while the owner was live, and a fresh handle acquired the lock immediately after the verification error.

## 2. Checks

- [x] 2.1 @unit (agent) Check the changed app, connector and platform code with formatting and lint -> on macOS, cargo fmt --check and all-target, all-feature host Clippy with warnings denied passed for kuru, kuru-connectors and kuru-platform. No Linux or Windows runner was available in this worktree.
