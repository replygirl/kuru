# Tasks

## 1. Recognize crate-visible test modules

- [x] 1.1 Reproduce the unrelated consumer selection using the existing Git fixture and a crate-visible helper with a name collision.
- [x] 1.2 Teach the workspace trace to handle the exact spelling and verify that mixed edits and ambiguous or public declarations retain downstream coverage.
- [x] 1.3 Document the boundary, compare the actual PR 613 filters and representative production edits, and run planning, lint, tooling, formatting and docs checks. The archive commit follows this one.

## Evidence

- The new fixture reproduced an extra terminal test batch before the change. The exact-diff planner, test filter and platform coverage tests then passed together. Delivery lint, tooling lint, formatting and documentation checks passed.
- On 78d25f43d..734924cf0 the change removed 255 runtime and 23 terminal names from the public caller trace. All 100 connector filters stayed byte-identical. The memory test that reads workspace sources was still selected.
- Replayed the production or mixed diffs ending at 048d2d389, 37d9997af, d9dd98b43 and ed46b9833. The sorted workspace matches were identical before and after the change for each diff.
