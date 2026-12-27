# Tasks

## 1. Reduce repeated catalog reads

- [x] 1.1 Measure column and index validation in a real initial migration and characterize their checks with focused tests on the original code.
- [x] 1.2 Batch the catalog reads within one schema validation and check exact results with the characterization and existing real-store tests. Verify formatting and host and Windows-target lint.
- [x] 1.3 Compare release builds on the same host, verify readiness and engine counts, and record the observed before and after medians in the proposal.
