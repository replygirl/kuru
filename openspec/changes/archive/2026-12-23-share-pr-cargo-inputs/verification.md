# Verification

## 1. Reuse of main caches [critical]

- [x] 1.1 @integration (agent) compare the recorded Linux, macOS and Windows cache producer and consumer environments to the updated workflow -> Compared the restore prefixes of the successful main run 51352871783 to the matching jobs of PR run 51364192373. The PR missed the cache on Linux, macOS and Windows. Both CARGO_* environment blocks now match the producers exactly. The PR save-if value is still false.
- [x] 1.2 @integration (agent) validate workflow lint, repository checks and run the real planner against a native application diff -> Workflow lint, repository invariants, bundle preparation and format checks passed. The actual diff from 9d95c5e6 to b2f8dcdb still plans the same three hosts and four test tasks, with no changes to the selector or test scripts.

- [x] 1.3 @runtime (agent) inspect the hosted PR worker cache step in Actions -> On PR #382, run 51371525473 job 158717588216 restored v0-rust-quality-lint-Linux-x64-d934de03-963cfed4 from main through the producer prefix despite the new manifest suffix. The run then caught a workflow guard that read a comment as a call. The corrected job-target guard and the producer settings regression passed locally, along with delivery lint, actionlint and formatting. This change alone selects Ubuntu. macOS and Windows restore behavior awaits an eligible native diff.

Check hosted restore logs for each eligible OS. Cache availability depends on runner version, retention and the base branch.
