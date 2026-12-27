# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Inspect a project with legacy data and no activated store through MCP -> Before the fix the real MCP process invented a current pool. It now refuses inspection, leaves legacy bytes unchanged and prints a local diagnostic without disclosing paths on the wire.
- [x] 1.2 @integration (agent) Deliver outside mail through a real session -> The lost-reply runtime test first found no selected mode. A real revision now retains project, mode and session and a second attempt returns the single delivery.
- [x] 1.3 @regression (agent) Settle a turn then fail downstream cleanup -> Before the fix the child returned unavailable after committing. The CLI test with a downstream DELETE returning 403 now receives both the answer and session. Unsuccessful operations retain their primary error.
- [x] 1.4 @regression (agent) Write one reply slowly while making progress, then block another -> The framed writer test refreshed the idle deadline only for accepted bytes, waited for the final flush and refused a stalled reply. All 28 focused CLI, control, connector, platform and runtime tests passed on macOS with synthetic data. Host Clippy and docs:check passed. Cross-platform coverage runs in CI.
