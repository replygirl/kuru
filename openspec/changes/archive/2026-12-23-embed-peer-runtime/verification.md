# Verification

## 1. Native embedding [critical]

- [x] 1.1 @e2e (agent) Run the sample host offline using a fixture provider and isolated project -> The sample host ran as an independent process with a loopback inference fixture and an isolated store. A completed terminal event contained Final answer. The host dispatched its own bundled service and supervisor.
- [x] 1.2 @integration (agent) Exercise unapproved and changed workspace claims -> Declining the first review left no session, store or file. The resumed session needed another decision. After a new AGENTS.md appeared, the sample showed that source before reopening and the user could decline.
- [x] 1.3 @e2e (agent) Exercise approval, denial, stale decisions and bounded tool work -> The exact offered action wrote the expected bytes. A deny policy prevented the offer and write. A two-action batch with a one-call limit did not offer a second write. The three ordinary control tests also passed for closure, incomplete display and separate workspace review.
- [x] 1.4 @e2e (agent) Cancel active work, shut down and reopen -> Cancellation at the open offer returned a cancelled terminal event and produced no file. The same session ID reopened after shutdown, completed the approved action and released the owner.

## 2. Compatibility

- [x] 2.1 @regression (agent) Check the ordinary host, four mode baselines, documentation and native sample build -> All six SDK and control cases and all five runtime baseline tests passed on macOS. The sample built with the ordinary entry point. The app passed macOS and Windows-target Clippy and formatting. The docs build and local link checks passed. Native execution on Linux and Windows remains with CI.
