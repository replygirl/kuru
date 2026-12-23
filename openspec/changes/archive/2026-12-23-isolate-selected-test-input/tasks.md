# Tasks

## 1. Keep selection private to the runner

- [x] 1.1 Test an input-consuming child across multiple filter batches, including a failure after the first batch.
- [x] 1.2 Give selected tasks empty input and document the behavior in the development guide.
- [x] 1.3 Replay the failing PR diff and verify all selected names reach the tasks. Run the repository fixture and shell checks.

## Evidence

- The repository fixture read `case_062_…` on stdin and failed with exit 24 before the fix. It passed afterward, including the empty-suite fallback, later-batch failure and exact vector comparisons.
- Replayed the actual changes from `5aadf221` to `2ef595ae` with a child that reads to EOF. It previously consumed 59 names (3,839 bytes). The fix delivered all 155 selected names as arguments across two batches and zero bytes on stdin. The `4929f56d` to `6c0aaacc` replay likewise matched all 122 selected names with empty input.
- The delivery package's shell and Rust lint, repository invariant check and diff check passed locally. Native PR execution follows the push.
