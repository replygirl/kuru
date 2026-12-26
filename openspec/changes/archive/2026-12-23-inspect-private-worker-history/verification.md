# Verification

## 1. Owner-bound reads [critical]

- [x] 1.1 @integration (agent) Open and navigate a paged selection in managed project memory while another revision is written -> passed on macOS, all three facade::workers tests using managed Dolt after the package prefetch. A 257-record index stayed on one revision after a later write, a full last page kept its selection, an expired view and wrong session failed closed and dropping the page released its retained cut.

## 2. Explicit private output [critical]

- [x] 2.1 @e2e (agent) List a retained session and export one worker through the real CLI -> passed in the native accounts::workers fixture on macOS. Listing returned only two identities and outcomes. An explicit child export produced one checked JSON file. Selecting the child from a fork and opening an occupied path left the destination absent or unchanged and printed no private body.
- [x] 2.2 @e2e (agent) Reopen a delegated session in a real terminal and view a worker -> passed both native accounts::workers tests on macOS with an isolated provider. The reopened session displayed the child's parent, brief and declined tool call in a completed terminal frame. The follow-up request excluded that material. The two inspection tests covered close, pending reads, stale checkout, cancellation, session switch and busy input. The public control projection test passed.

## 3. Regression

- [x] 3.1 @integration (agent) Fork, export, remove and purge under existing session and project rules -> passed in the CLI, managed memory and three session_export tests on macOS. The fork had no worker rows, ordinary export omitted worker content and removal preserved the original list. Reopening retained the private record until explicit project purge.
- [x] 3.2 @regression (agent) Run formatting, affected lint, documentation, metadata and CoSpec checks -> passed cargo fmt, the documentation format, lint, build and content checks, repository metadata, diff whitespace, strict change validation and 16 focused tests on macOS. The local debug linker reported the existing large unwind section warning. Combined Clippy, coverage and native Windows and Linux execution remain with integration or CI. No live accounts used.
