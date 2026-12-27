# Verification

## 1. Source selection [critical]

- [x] 1.1 @integration (agent) Read complete builder-produced tar and gzip streams with a source prefix, directories, regular files and a leading comment -> The complete source-tree fixture recovered the exact revision marker and the empty, text and binary payloads at the three limits. The API only returns in-memory slices. A local Git archive used the same 52-byte comment form.
- [x] 1.2 @integration (agent) Decode ambiguous paths, physical duplicates, links, metadata overrides and truncated, corrupted, concatenated or over-limit inputs -> The malformed fixtures rejected unused unsafe names, conflicts in both orders, duplicate records, disallowed metadata, hard and soft links, one-over budgets, corrupt trailers and concatenated streams.

## 2. Existing contracts

- [x] 2.1 @regression (agent) Run archive checks, the independent line coverage gate and the native bundle workflow contract -> All 12 archive tests and all five bundle-build tests passed locally, including the exact locked dependency inventory mutation check. Standalone coverage reached 391/396 lines (104/104 in the new reader). Host and cross-target Windows Clippy and code formatting passed. Native Windows execution remains for CI.
