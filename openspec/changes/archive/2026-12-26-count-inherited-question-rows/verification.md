# Verification

## 1. Inherited transcript alignment [critical]

- [x] 1.1 @regression (agent) Exercise a later answer in real source history with the old offset -> The real Dolt fixture tests::fork_search::a_part_searches_the_conversation_its_fork_inherited failed before the offset correction with “settled source” caused by “public transcript source changed”. The fixture closes the store before releasing its directory on lookup errors.
- [x] 1.2 @integration (agent) Search the fork while the source is pending and after dismissal -> The corrected fork test passed on macOS against isolated Dolt. Full hits including source addresses matched after the first answer in the pending turn and after dismissal of the next question. Nested forks, repeated source wording and exact reopen checks passed alongside four related runtime question tests (5 passed).
- [x] 1.3 @unit (agent) Check the public question row contract and affected packages -> The three memory tests passed on macOS for exact public question rows and part and human search on plain and sealed stores. Cargo fmt and host Clippy with all targets, all features and denied warnings passed for kuru-memory and kuru-runtime. Strict Cospec and managed drift checks passed.

The checks were scoped to the affected packages on macOS. Cross-target and full native suites were left to CI because the fix changes only platform-independent row counting.
