# Tasks

## 1. Windows update

- [ ] 1.1 Reproduce the first-move sharing failure with real incompatible handles and keep the failing Arm64 recovery scenario as the end-to-end regression.
- [ ] 1.2 Add a platform reservation for the held file and verify a second incompatible reader cannot enter until it drops.
- [ ] 1.3 Reserve access before the trusted helper and crash fixture move the original. Verify a released blocker, persistent blocker and changed evidence without replaying a move or weakening receipt recovery.

## 2. Integration

- [ ] 2.1 Document first-move contention and verify the guide, repository checks, native behaviors and cross-target diagnostics.
