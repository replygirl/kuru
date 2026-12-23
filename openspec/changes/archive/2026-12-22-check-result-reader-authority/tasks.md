# Tasks

## 1. Check the actor tool contract

- [x] 1.1 Require the actor-local reader and its identifier alongside the four existing tools in mode_baseline_tests.rs.
- [x] 1.2 Run the real mode baseline and private reader tests, including cross-caller denial.

## Observations

Ubuntu job 158198534442 detected the stale four-tool list. On macOS all nine mode and result tests passed with the complete list, required identifier, closed schema and actor isolation, including actual shell output, a second actor and the bounded read cursor. Runtime lint and code formatting passed.
