# Verification

## 1. A server that leaves during the check is no server [critical]

- [x] 1.1 @regression (agent) Stop a real engine after the check has logged in, once before the identity queries and once after them -> With the old code on macOS, leaving after the queries gave the exact CI error, `verify published memory endpoint identity: pool timed out while waiting for an open connection`. Leaving before them gave the same timeout from the login step. With the change both report no live endpoint, and a new open then starts its own engine. Test gates hold the check until the engine has been reaped, so no timing is involved.
- [~] 1.2 @regression (agent) Repeat 1.1 on Ubuntu and Windows -> defer: those systems run in the pull request's checks, and the pull request records the result.

## 2. A server that is still there keeps its failure [critical]

- [x] 2.1 @integration (agent) Check a port whose listener never answers -> The original `authenticate published memory endpoint` failure came back, before and after the change.
- [x] 2.2 @unit (agent) Classify failures after a wrong identity, a wrong directory, an unexpected packet and a missing row -> None counted as a lost connection. A wrong identity stayed decisive after a later connection was lost.
- [x] 2.3 @integration (agent) Run the existing endpoint, lifecycle and startup tests that this code serves -> All 19 selected tests passed on macOS, including the reset endpoint, attached inspection, identity rejection and startup tests. Clippy reported nothing for macOS or Windows x64. The full package suite runs in the pull request checks and was not run locally.
