# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Run a job whose detached child holds both pipes beyond root exit -> The detached writer originally held the job beyond the test deadline. The regression now passes with the real exit status and bounded output before the detached writer is released.
- [x] 1.2 @integration (agent) Hold a child in the original group after root exit, then allow output -> The native job_exit_drains_only_after_the_last_owned_writer_exits case passed with the late in-group output intact. All 19 selected connector checks passed, including safe partial diagnostics.
- [x] 1.3 @integration (agent) Exercise stop, loss of ownership and teardown under the unchanged handoff contract -> Eight platform checks passed, including consumed waits and cancellation after reaping. The job tests also passed on takeover, stop, loss, delayed lease release and shutdown. Host Clippy passed.
