# Verification

## 1. A refused request has a known outcome [critical]

- [x] 1.1 @regression (agent) Hold a real decision pending, then write and switch sessions from another client and ask the owner to retire -> On unchanged code the write failed with "write outcome is uncertain; further client mutations are blocked", and retirement failed with "memory service storage operation failed", the error from the CI job. The switch failed as uncertain before `facade/driver.rs` changed. With the change all three are answered: the write and the switch as not started, and retirement declines while others are attached. The same client then switches and writes without recovery. An owner left idle retires with a decision pending, and the next open recovers it.
- [x] 1.2 @regression (agent) Run a dream step while an admitted request is still running -> On unchanged code the step failed at once with "a mixed dream needs exclusive access to both stores". It now waits, a new request is refused meanwhile, and the step completes when the running request ends.
- [x] 1.3 @integration (agent) Repeat the test that failed in job 160045023948 -> On macOS under heavy load it passed 21 of 21 runs together with the new regressions. The cause was not timing alone: the gate refused every retirement request while a decision was pending. The test passed before only when the owner had already retired by itself.
- [x] 1.4 @integration (agent) Run the runtime's dream, personal memory, resume and admission tests -> 78 passed on macOS. No test drives a refusal at the exact moment of turn admission, because an earlier read in the same turn is normally refused first.

## 2. Compatibility

- [x] 2.1 @unit (agent) Check the private protocol pin, the driver tests, and scoped lint for the host and the Windows target -> The pin passed at 2.19 without its recording variable, and its only other difference is the new fault. All driver tests passed. Clippy passed for both packages on both targets. Native Linux and Windows runs remain with CI.
