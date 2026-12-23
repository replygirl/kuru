# Verification

## 1. Retained native progress [critical]

- [x] 1.1 @integration (agent) exercise retained process groups and the platform Job fixture -> Three focused macOS platform tests passed. The root exited with a live descendant, repeated root observations stayed unchanged, and a real second sweep required freshly observed membership before exact reap. The separate Windows Job fixture now checks root exit, unchanged membership and release. Native Windows execution remains in CI.
- [x] 1.2 @unit (agent) feed changing membership, repeated samples and controlled time -> Ten targeted RPC and cleanup tests passed on macOS. The paused-clock cleanup window advanced beyond a single interval on decreasing membership, held its deadline on repeated samples and refused late renewal.

## 2. Shutdown and retained ownership [critical]

- [x] 2.1 @integration (agent) drive a checked HTTP session through a delayed lock and deletion with a controlled clock -> Eight shutdown tests passed on macOS. A real MCP DELETE completed after a delayed state handoff and server response exceeded the former aggregate limit together. Two continuously held aliases reported unconfirmed shutdown in a single paused-clock interval and could be closed after release.
- [x] 2.2 @integration (agent) close a compiled stdio peer and exercise bounded pipe activity with controlled time -> The compiled peer supplied a diagnostic only after observing input EOF and Kuru received it before confirmed close. Paused-clock checks distinguished a worker that never accepted a close from accepted cleanup, and proved stderr progress extended the drain only up to one tail of new bytes.
- [x] 2.3 @integration (agent) cancel calls, lose a runtime and repeat close at reply publication -> The first wider run exposed a premature retained state after setup failure. The worker now finishes its first checked attempt before reporting uncertainty. On rerun all 65 targeted macOS connector cases passed, including setup failure, cancelled startup and call, parent runtime loss, worker hold release and synchronous repeated close.
- [x] 2.4 @regression (agent) exercise unconfirmed closure and stderr projection -> The 65-case rerun included failed HTTP close without a replay, alias-local failures, denied recovery and compiled stderr containing a fake secret plus control bytes. Native cleanup and projection assertions passed.

## 3. Delivery

- [x] 3.1 @regression (agent) run scoped macOS tests, host and Windows-target Clippy, formatting and public documentation checks -> Host and x86_64 Windows-target Clippy passed for kuru-platform and kuru-connectors, together with mise format:check and docs:check. Generated artifacts, links and anchors passed. Local execution used macOS. Native Linux and Windows behavior and workspace coverage remain CI gates. No live provider or deployment was needed.
