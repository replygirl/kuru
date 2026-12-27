# Tasks

## 1. Real directory replacements

- [x] 1.1 In `packages/kuru-platform/src/fs/exclusion.rs`, replace the selected private leaf and the enclosing tree in separate handle lifetimes. Verify both substitutions are rejected by the retained reservations and run the exclusion tests with host and Windows target lint.

## Evidence

Native Windows x64 jobs 160839619499 and 160839510874 and Arm64 preflight job 160845052166 reported OS error 5 in `reserves_an_entire_tree_but_checks_the_private_leaf_exactly`. The reports did not identify a failing line. Reviewing the handle lifetime showed the exclusion retained an open descendant during the enclosing rename, the restriction described in `packages/kuru-platform/tests/filesystem.rs`.

All six `fs::exclusion::tests` passed on macOS with all features. Real directory moves produced distinct replacement identities. Both live reservations rejected private verification, ordinary exclusion checks and macOS policy resolution after substitution. Package formatting, all-target Clippy with warnings denied on the host and both Windows MSVC targets (x64 and Arm64), and the managed-file check passed. The repaired native Windows tests await hosted execution.
