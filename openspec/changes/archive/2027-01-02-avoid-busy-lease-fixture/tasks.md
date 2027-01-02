# Tasks

## 1. Lifecycle lease fixture

- [x] 1.1 Launch the controlled reader directly with `/bin/sh` in `packages/kuru-memory/src/server_tests.rs`. Repeat the focused lease test and run the spawn gate checks to verify that observation continues after an error and that the lease stays held until child exit. The archive commit follows this one.

## Evidence

- Ubuntu coverage [job 165141290784](https://github.com/replygirl/kuru/actions/runs/53324568433/job/165141290784)
  failed at `cleanup_observation_error_keeps_actual_lifecycle_lease_until_child_exit`
  with `Text file busy (os error 26)` when starting the fixture. This test now
  writes no executable. The same spawn gate, FIFO and lease checks still run.
- On macOS, after `mise run //packages/kuru-memory:bundle:prepare`, the
  all-features memory library test binary passed all ten `spawn_gate` checks
  and the three server cleanup checks with two test threads. The lease test
  then passed 20 additional exact runs. Linux coverage remains for hosted CI
  because macOS does not enforce the same executable write exclusion.
- `mise run format:code` and `mise run //packages/kuru-memory:lint` passed.
