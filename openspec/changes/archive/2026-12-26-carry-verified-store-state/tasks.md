# Tasks

## 1. Preserve proof

- [x] 1.1 Audit pending operations, promotion, usage and read-proof publication. Verify poison handling with retained state.
- [x] 1.2 Carry checked values through migrations, session continuations, export, history and state cut boundaries. Inspect storage reads fed by outside values.

## 2. Check unchanged behavior

- [x] 2.1 Verify existing real-store, receipt, cursor, migration and historical compatibility evidence without re-recording pins.
- [x] 2.2 Run package, repository and Cospec checks and record outstanding target checks.

## 3. Exclude the isolated mutation fixture from the shipped store

- [x] 3.1 Match both private `fixture_commit_malformed_state` implementations to their only caller in the test-support module and check both build configurations.
