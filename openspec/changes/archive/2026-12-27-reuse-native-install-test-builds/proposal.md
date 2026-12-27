# Proposal

## Why

The [macOS install job](https://github.com/replygirl/kuru/actions/runs/52122602789/job/161171891071) exhausted its 45 minutes during Homebrew upgrade. The npm terminal test recompiled the runtime and app under a second profile, and this job also ran 722 seconds of macOS lint.

## What Changes

- Route the installed npm terminal case through the TUI package's existing test profile in `apps/kuru-tui/mise.toml` and `packages/kuru-delivery/mise.toml`.
- In `.github/workflows/native-tests.yml`, budget the extra lint and cleanup on the CI macOS install runner. Extend delivery checks and contributor docs.

## Impact

Preserve job count, required checks, release builds, candidate identity, secrets and all native acceptance tests. Other installation jobs keep their existing budget.

## Surfaces

- [ ] interactive
- [x] deploy — native installation CI
- [ ] integration
- [ ] agent-behavior
