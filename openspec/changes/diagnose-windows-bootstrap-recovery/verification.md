# Verification

## 1. Native Windows recovery failures [critical]

- [ ] 1.1 @regression (agent) exercise the real bootstrap with the destination held against replacement before and after the change -> the outer error adds the nonzero native move code while preserving the previous executable and cleaning up the stage
- [ ] 1.2 @integration (agent) force the native crash fixture to exit before its checkpoint -> report the child diagnostic and status and leave the original installed
- [ ] 1.3 @e2e (agent) run the full large-image receipt and recovery test repeatedly on Windows ARM64 -> reject both oversized records, restore the exact old executable and finish the subsequent installation
- [ ] 1.4 @integration (agent) exercise a marked and unmarked executable on native Windows -> execution tracking still detects a launched candidate and stays quiet for the original

## 2. Scope and portability

- [ ] 2.1 @integration (agent) run package tests, formatting and Windows lint and inspect the final diff -> checks pass and no temporary CI edits remain
