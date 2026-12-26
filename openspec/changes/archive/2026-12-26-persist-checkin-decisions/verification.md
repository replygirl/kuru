# Verification

## 1. Durable private receipts [critical]

- [x] 1.1 @integration (agent) exercise reservation, charge and exact immutable publication through two accessors and reopen -> PASS. Two accessors observed the same preparing and charged receipt, and the reopened store recorded exactly one uncertain send.
- [x] 1.2 @runtime (agent) interrupt before and after charge, after settlement and after publication, retain uncertainty and refuse substitution -> PASS. The private-history and two-handles cases cover dispatch loss, publication with a lost retirement, a conflicting receipt and recovery after settlement.

## 2. Local decisions [critical]

- [x] 2.1 @e2e (agent) inspect history, edit personal limits and switch off selected plans in two profiles through the CLI -> PASS. A real CLI with two named profiles read history and switched off a single profile. The cap review PTY proved refusal and accepted edits, isolated from unrelated project configuration.
- [x] 2.2 @e2e (agent) check rendered off control, including the busy path and the retained draft, through a real terminal -> PASS. The native busy terminal test kept a prior queued draft through /checkins and /checkins off all. Inspected the captured 100-column frame with both limits, the off result, queue and cancellation hints visible.
- [x] 2.3 @integration (agent) preserve off when isolated task removal fails and allow retry without re-enabling -> PASS. Synthetic removal failed after durable withdrawal, then succeeded on retry. No host registration was changed.

## 3. Authenticated off [critical]

- [x] 3.1 @runtime (agent) exercise a current sender, another room, a guest and an owner and refuse stale or misrouted replies -> PASS. The guest test rejected a different room and a global request, ignored stale messages and allowed the current owner to stop the rest. The loopback Telegram check stopped delivery without a model call.
- [x] 3.2 @regression (agent) check ordinary receiver controls, command parsing, formatting, lint, docs and repository checks -> PASS locally on macOS. Focused all-feature app runs passed 10 library and 7 CLI/terminal checks including command help, pending answers, restart and the existing busy palette. Cargo formatting, app host Clippy, repository checks, docs formatting, lint, build and link checks passed. Full suites, other hosts and coverage remain with CI. Native credentials and OS registration excluded here, using synthetic setup and cleanup fixtures.
