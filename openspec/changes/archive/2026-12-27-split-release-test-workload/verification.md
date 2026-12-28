# Verification

## 1. Complete Ubuntu release tests [critical]

- [x] 1.1 @runtime (agent) Inspect the GitHub-hosted Ubuntu Release test job -> [Job 161430324011](https://github.com/replygirl/kuru/actions/runs/52203440902/job/161430324011) started at 01:36:47 UTC. Cargo finished the TUI build at 02:17:20. GitHub stopped the job at the hour limit while memory and terminal tests were still passing. Planning was skipped.
- [x] 1.2 @regression (agent) Run the workflow contract on the original and revised job -> `required_release_checks_precede_the_only_publication_job` failed on the missing matrix before the change and passed with both task selections, the quoted Secret Service invocation and the plan dependency.
- [x] 1.3 @integration (agent) Compare the two dry runs with the local aggregate using the workflow's pinned mise -> The verified macOS Arm64 mise 2026.9.18 executable resolved one app command and eight package commands from the workflow selectors. The sorted commands matched `mise run --dry-run test` exactly with no duplicates. Both workers retained memory prefetch.
- [x] 1.4 @integration (agent) Check the release contracts, workflow lint and documentation -> `mise run //packages/kuru-delivery:test:release-contracts` passed 76 tests with three opt-in cases ignored. `mise run format:check`, `mise run lint:tooling`, `mise run docs:check` and `git diff --check` passed.
- [~] 1.5 @runtime (agent) Inspect the split jobs on GitHub-hosted Ubuntu -> defer: Release runs only on main after merge. Verify both native Secret Service test legs and the dependency lock checks on the next authorized dispatch.
