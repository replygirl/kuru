# Verification

## 1. Retirement and settlement [critical]

- [x] 1.1 @e2e (agent) run real standalone commands with the legacy setting and inspect owner and engine endpoints -> On macOS the isolated native CLI case and its seven support checks passed. An authenticated client kept the same generation and Dolt endpoint across the first command. Both endpoints were gone after final detach and again after the standalone command with a legacy value of 300. A later catalog included both session IDs.
- [x] 1.2 @integration (agent) pause an accepted read and write, then drop the clients -> The native macOS fixtures paused accepted reads and writes across disconnect, verified the owner lock and lifecycle lease stayed held during the pause and were both free after settlement, and found the committed write on reopen.
- [x] 1.3 @integration (agent) exercise native process election, starter handoff and teardown races -> All 12 focused memory tests passed on macOS. The owner waited for its starter across an early peer exit and released both locks after the final authenticated detach. Clients blocked during endpoint retirement and after engine reap elected a new generation and recovered the exact pre-shutdown session record. One native two-client run observed owner release 100 ms after final detach, with no latency assertion.
- [~] 1.4 @integration (agent) exercise the portable lifecycle checks on other native hosts -> defer: This host is macOS. Native Linux and Windows lifecycle checks and workspace coverage run in pull request CI.

## 2. Compatibility and documentation

- [x] 2.1 @regression (agent) run schema and launch compatibility tests -> On macOS both parser and schema accepted 0, 30 and 300, preserved the default of 30 and rejected negative, fractional and out-of-range values. The internal launch test accepted older field layouts and rejected invalid or surplus arguments.
- [x] 2.2 @regression (agent) validate docs, formatting and changed packages -> The delivery fixture confirmed its cold-open measurement budgets still match their sources. The public docs built and passed content, link and anchor checks. Repository formatting and package lints for memory, core and TUI passed on macOS.
