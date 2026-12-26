# Tasks

## 1. Test the existing behavior

- [x] 1.1 Keep a direct Cargo.lock edge in both comparisons and assert the control selects only the consumer graph.
- [x] 1.2 Exercise the actual planner, demonstrate that accepting the orphan feature fails the assertion, and confirm the original planner passes.

## Observed checks

The real planner test passed with the direct-edge control. In a private worktree a temporary mutation accepting the isolated `read` line failed the new assertion with `shared=false` and the three consumer suites. Restoring the byte-identical parser and rerunning the same test passed. No production scripts changed.
