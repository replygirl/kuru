# Verification

## 1. Client contract [critical]

- [x] 1.1 @e2e (agent) start a real host and attach a relay, then submit a turn -> On macOS a host and a second CLI process observed identical sequential activity, usage and terminal answer, retained after reopening. A piped script received the pending replies on EOF.
- [x] 1.2 @integration (agent) disconnect, reattach and simulate slow delivery -> A real relay reattached during a held hook and received a gap and the active ID. A stalled receiver overran the ring, recovered at the snapshot sequence and received the next event exactly once.
- [x] 1.3 @runtime (agent) exercise public event projection with private sentinels and tool arguments -> The public projection test passed with private history, actor, selection reason and raw argument sentinels. The headless compatibility cases passed in the same focused run.
- [x] 1.4 @regression (agent) end a relay whose host has already answered and left -> Hosted CI and 2 of 25 repeated macOS runs saw an attached client exit with an error after a clean detach. With the disconnect handling removed, the relay test failed with a broken pipe. It now ends cleanly and still delivers the host's last answer in 32 repeated exits. A second case covers a connection reset, which only Linux reports, so its proof remains with CI.

## 2. Ownership and deployment [critical]

- [x] 2.1 @integration (agent) exercise wrong proof, incompatible versions, missing hosts, overlong frames and unauthorized requests -> Real IPC rejected a reflected server proof and oversized frame. Stale discovery was replaced with two fresh secrets. Incompatible version, missing host, unknown method and observer submission failed with no unintended effect.
- [x] 2.2 @e2e (agent) detach all clients during accepted work, await shutdown, reopen the session -> Both clients detached at the blocked pre-turn hook. After its allow response the host finished, and a new CLI process exported exactly one persisted answer. The original empty hook response correctly stopped dispatch during fixture development.
- [x] 2.3 @equivalence (agent) inspect help, docs and host and Windows builds -> Control and attach help, installed manual, formatting, docs, repository and host and Windows-target Clippy passed locally. Two native CLI, six MCP and two runtime cases passed alongside focused headless and endpoint coverage. IPC uses private local platform transports. Native Windows and Linux execution await CI.
- [x] 2.4 @regression (agent) test the shared line reader and writer in their own package -> Hosted Windows x64 coverage of kuru-platform fell to 94.67%, because only other packages ran this code. Two package tests now cover whole, empty, oversized and unfinished lines, a failed write and an abandoned one. Both passed on macOS. The Windows figure remains with CI.
