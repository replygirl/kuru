# Tasks

## 1. Correct SQL and revision evidence

- [x] 1.1 Run isolated failing cases before correction, verifying the actual engine diagnostics for historical schema reads and the native merge subject.
- [x] 1.2 Force a valid batch to fail at the operation insert and verify unchanged message, state, receipt and revision observations.
- [x] 1.3 Recognize Kuru history subjects consistently across inspection and sealed replay. Verify both projections, invalid subjects and retained protected history.
- [x] 1.4 Preserve unrelated failures on historical selection. Verify missing and out-of-range schemas, genuine SQL failure and deadline propagation.
- [x] 1.5 Clarify the storage classification and historical refusal in the memory reference and verify documentation, memory formatting and lint.
