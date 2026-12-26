# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Repeat one checked round over two request attempts -> The new round test and history-free correction test passed on macOS. The repeated request retains one copy of sanitized evidence. The provider chain fixture refused to forward live receipts or partial calls.
- [x] 1.2 @integration (agent) Run provider, cancellation and structured answer cases against synthetic HTTP peers -> Seven runtime tests, exit-dream revalidation and eight synthetic HTTP provider cases passed, including separate consent, accounting per actor, answer schema enforcement and refusal after dispatch loss. No live account was used.
- [x] 1.3 @integration (agent) Run the terminal and unattended delivery fixtures together -> 31 terminal tests and two additional trust cases passed across the two filtered runs. The new unreviewed-destination gateway test observed no HTTP request or target file even for a paired approver. Host Clippy, formatting and docs checks passed.
