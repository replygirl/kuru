# Verification

## 1. Select test dependencies [critical]

- [x] 1.1 @integration (agent) Replay local and consumer edits and a real memory change -> The Git fixture selected the enclosing caller for direct edits and dependency changes, including repeated outer names and a consumer crate. It excluded unrelated SQL callers. Replaying ed87aa79, 96df2a79, a38999fc and 2e0e2ab4 kept the nested memory test in all four. The parts panel replay retained all 310 prior names including both observed terminal regressions.
- [~] 1.2 @runtime (agent) Run the selector through hosted pull request checks -> defer: hosted checks require the pushed PR. Its required gate must pass before merge.
