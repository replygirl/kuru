# Verification

## 1. Unix transaction ownership [critical]

- [x] 1.1 @regression (agent) Keep a duplicate lock descriptor open across owner drop -> on macOS arm64, `unix_update_releases_its_lock_while_a_duplicate_remains_open` returned `another update or recovery owns the installation` after owner drop on the previous implementation. With the guard, the same test passed. The live owner blocked a contender, then the next owner acquired the identical file while the duplicate remained open.
- [x] 1.2 @integration (agent) Run native Unix update and delivery tests -> all nine Unix tests passed on macOS arm64, including interrupted recovery, unknown evidence and live contention. The delivery suite passed 566 tests. Four opt-in Homebrew, npm, pnpm and previous-release checks require separate package or release fixtures and were excluded from the ordinary task.

## 2. Build coverage

- [x] 2.1 @integration (agent) Compile the ordinary delivery library and lint all features -> the default-feature delivery library check, all-target all-feature delivery lint and workspace code formatting passed on macOS arm64. The docs build, content, links and anchors also passed.
