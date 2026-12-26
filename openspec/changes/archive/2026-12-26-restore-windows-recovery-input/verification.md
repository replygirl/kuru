# Verification

## 1. Hidden recovery input [critical]

- [~] 1.1 @regression (agent) Run the ConPTY wrong-key and Ctrl+C cases with the observer's unusual console baseline -> defer: Windows CI job 160651016411 recorded input 435 before and 439 after refusal. Output stayed 3 and the title was restored. Pinned crossterm 0.29.0 unconditionally enabled the echo flag when leaving raw mode. The updated native test checks raw input during the prompt, exact final modes, title, refusal text and absence of the synthetic reply. This macOS host cannot run ConPTY.
- [~] 1.2 @e2e (agent) Repeat cancellation with redirected standard output -> defer: The additional NUL stdout case compiled under Windows lint. Native Windows CI must exercise the real standard error prompt, Ctrl+C handling and independent mode comparison.
- [x] 1.3 @e2e (agent) Run the Unix PTY recovery and first-use handoff tests with synthetic replies -> Both focused tests passed on macOS after offline supervisor preparation. The real PTY restored the terminal on refusal, Ctrl+C and interruption without echoing the sentinel. The first-use PTY checked confirmation, interruption and release of the caller before the prompt.

## 2. Platform checks

- [x] 2.1 @runtime (agent) Check the Windows application and platform code plus the ConPTY fixture under Windows target lint -> The TUI and platform Windows x64 Clippy tasks passed with all targets and features and warnings denied. Code formatting and managed-file drift checks passed. The source and fixture patches also passed a read-only application check against the later queue.
