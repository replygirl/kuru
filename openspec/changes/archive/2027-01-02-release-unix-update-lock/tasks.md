# Tasks

## 1. Release the Unix installation lock

- [x] 1.1 Add a deterministic duplicate-descriptor regression in unix_update.rs and observe it fail before the change and pass after it.
- [x] 1.2 Enable the delivery lease module on Unix and guard the lock immediately after acquisition. Verify default-feature compilation, delivery lint and formatting.
- [x] 1.3 Run the delivery suite and record the recovery and lock evidence in verification.md. The archive commit follows this one.
