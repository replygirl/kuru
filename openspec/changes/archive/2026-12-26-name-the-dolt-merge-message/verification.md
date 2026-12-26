# Verification

## 1. Reconcile the candidate with the live revision [critical]

- [x] 1.1 @equivalence (agent) run the branch-procedure scanner and all its negative cases unchanged -> The source scan first failed on the exact short flag in the merge statement. With the long option, all 4 unchanged branch procedure tests passed on macOS, including the negative SQL and proof construction cases.
- [x] 1.2 @integration (agent) run the existing real-store candidate reconciliation cases against the bundled Dolt runtime -> The bundled engine’s help lists the long merge-message option. All 11 existing candidate reconciliation tests passed against Dolt on macOS, including the persisted revision message, parent order, conflicts and exact promotion. Package formatting passed. Native Windows and Linux checks run in CI.
