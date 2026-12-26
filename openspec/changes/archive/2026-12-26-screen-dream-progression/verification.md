# Verification

## 1. Dream and session controls [critical]

- [x] 1.1 @regression (agent) Run actual dreams after undo and restore and at capacity -> The isolated runtime reproduced `stage identity already active` and `invalid active part count` before the fix. The restored-peer case now retains summaries and learning. The capacity case preserves an admitted proposal, the prior step and an independent stage, then retries after undo.
- [x] 1.2 @regression (agent) Reopen with a running procedure after losing its owner -> The managed owner-loss case originally returned no procedure. The same session now recovers the completed first step, exits immediately and refreshes the stopped state without asking a provider.
- [x] 1.3 @regression (agent) Review an older candidate after later development -> Rejection originally failed because the observations had moved. The managed-service fixture stages and reopens, learns again and refuses acceptance. Rejection discards the older candidate, preserving the live hash, threshold and one-time consumption without inference.
- [x] 1.4 @integration (agent) Exercise forged evidence, changed refs and checked development through the private memory protocol -> A real Dolt reconciliation with different live development and cursor values returned both original values. Changed head, forged base and head, wrong project and invalid session were refused. Recomputed evidence rejected altered values, versions, stage effects and invented refusal labels. The runtime also rejected a manually changed head.
- [x] 1.5 @integration (agent) Verify private protocol pin and curated guidance -> Four private memory cases passed including the unblessed pin and operation contracts. Protocol 2.43 adds only the checked development read.
- [x] 1.6 @e2e (agent) Exercise terminal dream review with isolated memory -> Both native PTYs passed against isolated stores. I inspected the completed 80×24 and 120×36 `/dreams` frames. Both showed the accepted first stage, 2 → 3 capacity, the refusal for track 2 and the undo key. Neither contained the private instruction. The second case proved exact candidate discard.

## Local checks

All 19 focused runtime cases passed together on the default thread stack with one test thread. The selection covered `tests::attention`, `tests::experience`, `dream::review::decision_tests` and the accepted and cancelled publication cases. The reopened-service fixture now drops its reclaimed runtime before quiescence and retains any test failure alongside cleanup errors.

The memory and runtime cases used packaged local Dolt. Provider interactions used local fakes. Host Clippy with all features and targets passed for memory, runtime and the app, as did rustfmt for the changed Rust files, `git diff --check` and `mise run docs:check` including the public build, local links and anchors.

Full coverage and native Windows behavior belong to CI. Cross-target lint is deferred to the adjacent comparison change on the same tree. Live provider calls are outside these local memory controls.
