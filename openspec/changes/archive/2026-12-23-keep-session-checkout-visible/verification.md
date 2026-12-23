# Verification

## 1. Workspace destination [critical]

- [x] 1.1 @regression (agent) Open the live picker with two linked checkouts in native PTYs -> Jobs 158932125282, 158932125332 and 158932125822 on d07e80e3c lost the live checkout pair. Both linked checkouts and separate shell markers passed on macOS after the fix. Hosted Linux and Windows rerun with the PR.
- [x] 1.2 @unit (agent) Render a long title, moved and missing checkouts and filter one by name -> The 120-column frame missed the running checkout before the fix. All three picker unit tests now pass with a 36-character ID, spaced checkout, long title, moved and unavailable names and exact resume filtering.
- [x] 1.3 @e2e (agent) Inspect a named pending fork at 80 columns -> Both real PTYs passed on macOS, including the 80-column pending fork, rename, reopen and transcript checks. An earlier local run mixed instrumented dependencies with an ordinary build and refused the unexpected profile files. Rebuilding cleanly with no LLVM instrumentation passed.
