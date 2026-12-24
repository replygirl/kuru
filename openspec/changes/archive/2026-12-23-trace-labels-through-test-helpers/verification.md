# Verification

## 1. Select a caller of the affected label [critical]

- [x] 1.1 @integration (agent) Replay a real catalog edit and isolated mixed fixture files -> The original ba2c5eb4 to 3aa27f52 diff now selects 310 local tests. All 298 prior selections remain and the additional 12 include real_pty_accepts_chat_navigation_commands_and_restores_terminal. All 31 repository validation tests passed, including helper collisions across files, old labels, nested helpers and full-owner fallback. Tooling lint passed.
- [~] 1.2 @runtime (agent) Run the selector through the pull request workflow on GitHub-hosted Ubuntu -> defer: GitHub runs after the archived branch is pushed. Local replay and the native delivery harness verified the selection script and exact test arguments.
