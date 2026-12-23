# Tasks

## 1. Spread broad selections

- [x] 1.1 Reproduce large selections landing on one worker, group the existing owners by estimated workload and retain each task once. The fixture initially put all three suites together. At 199 and 200 names it now separates only the larger selection. With two large selections it gives each its own worker.
- [x] 1.2 Run the plan and runner regressions, compare historical job matrices and run static and documentation checks. The plan and runner tests passed with shell lint, formatting, delivery lint, repository and documentation checks. Replays of c404e7fe, 114d0c0a and 28d5f069 each scheduled the original tasks exactly once across three workers. 541ddc1d retained one worker.
