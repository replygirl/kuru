# Tasks

## 1. Trace receiver tests and scope private labels

- [x] 1.1 Reproduce the missed direct and forwarded checks in the repository fixture and confirm unrelated calls stay out and empty selection still falls back.
- [x] 1.2 Link a file module to the unit tests in its immediate subdirectory and verify both the fixture and the original comparison diff.
- [x] 1.3 Confine private test helper labels to their module and verify a real comparison diff and positive controls for production and shared labels.
- [x] 1.4 Document the trace and run delivery lint, tooling, formatting and docs checks.

## Evidence

The real Git fixture first omitted both child tests, then picked up a sibling on a private label. Each assertion failed before its fix. The final fixture selected direct and forwarded calls, local old and new labels, and a shared label. Changing the root restored the broader search. Empty filters still ran the package.

Replaying the Rust diff from 2d3faf786 to 269404a57 added both missing connector checks to the original comparison check. The runtime filter fell from 182 names to four, including both offline mode checks, the live entry point and the general async test check.

The three repository checks for filtering, merge planning and platform scheduling passed. The final expanded filter test, delivery Clippy, tooling lint, formatting and documentation checks passed locally. Native CI runs on the PR and main.
