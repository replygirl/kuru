# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Compare default and named accounts for one project and alias outside the test-only namespace -> The new fixture compared production accounts without reading a secret. Two named users originally collided. The fixed test distinguishes both named users, verifies a repeat lookup and a different alias, matches the original default calculation byte for byte and creates no data directory.
- [x] 1.2 @integration (agent) Run the private tree and MCP operation tests with isolated fixtures -> Six connector cases and five directory-exclusion cases passed on macOS, including real contention and synthetic refusal cleanup. Both packages passed all-target Clippy. Formatting and documentation checks passed.
