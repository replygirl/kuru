# Tasks

## 1. Preserve local close proof

- [x] 1.1 Reproduce cancellation and incomplete teardown with isolated real SQL holds and the native publication lock. Observe failures on the uncorrected implementation.
- [x] 1.2 Keep admitted cleanup independent of its caller and distinguish confirmed closure from uncertainty. Verify that both regressions pass and a later close remains idempotent after confirmed success.
- [x] 1.3 Exercise neighboring pool-drain and publication-lock fixtures and check formatting and the owning package's lint.
