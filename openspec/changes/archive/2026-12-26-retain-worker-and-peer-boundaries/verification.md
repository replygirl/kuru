# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Ask for work consent in a mixed mode -> The mixed peer dispatch failed before the fix and passed with the shared ceiling. The granted-step and expiry fixture passed too.
- [x] 1.2 @regression (agent) Finish a worker with a bound subscription -> A bound subscription omitted the release before the fix. The release regression and six related connector checks passed, including the current-login guard.
- [x] 1.3 @regression (agent) Let an ordinary worker command time out after recording its outcome -> The nested timeout failed before the fix. The child and parent now finish with the checked receipt. All eleven selected runtime cases passed, including cancellation of owned shell descendants and the turn cap.
- [x] 1.4 @regression (agent) Inspect workers across turn boundaries -> Two revision-pinned worker index and transcript tests and two interactive review cases passed. Worker rows retain the originating turn and ordinal within each bounded page. The policy revision check passed on the combined worker branch.
