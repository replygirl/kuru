# Verification

## 1. Meaningful delivery [critical]

- [x] 1.1 @regression (agent) offer six large Unicode drafts to the speaking envelope and fill its residual space with marker-sized input -> The real six-draft runtime test counted five fragments before the fix, and the new marker-only case recorded a delivery. Both failed together in the focused reproduction and passed afterward with four full excerpts.
- [x] 1.2 @integration (agent) test escaped, tiny and redacted values at the limit -> The same tests retained both redaction markers, refused a notice without text, preserved the previous buffer on refusal, kept the escaped control case bounded and admitted a whole newline at the exact two-byte JSON budget. All 19 connector redaction cases passed.
- [x] 1.3 @eval (agent) run the real runtime tests for selection, speaking, work transfers and group interaction on deterministic providers -> 423 runtime cases passed on macOS with default stack sizes, including the real-store multi-session blend and checked interaction cases. Three selected app cases, host and Windows-target app and runtime lint, connector lint, format and docs checks passed. Native Windows and Linux execution remains for CI.
