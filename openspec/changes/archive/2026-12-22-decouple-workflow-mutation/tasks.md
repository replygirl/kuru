# Tasks

## 1. Workflow validation

- [x] 1.1 Check the failing CI fixture in `packages/kuru-delivery/tests/repo_validation.rs` and remove its dependency on a particular action revision. Verify the incident test rejects all four overrides.
- [x] 1.2 Run the full repository validation fixture suite and check the real workflows, formatting and strict archive.

## Evidence

All 28 repository validation tests passed locally, including the four separate diagnostics for the invalid workflow, job, step and script settings. The repository invariant check passed on the actual workflow files and Rust formatting passed. The changed pin already passed the formerly failing setup on both Windows architectures in CI. The full native suite runs on the PR.
