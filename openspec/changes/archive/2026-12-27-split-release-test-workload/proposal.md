# Proposal

## Why

[Release 52203440902](https://github.com/replygirl/kuru/actions/runs/52203440902/job/161430324011)
hit the Ubuntu job limit while memory and terminal tests were still passing.
The terminal app's Cargo test build finished more than 40 minutes into the
job while the package suites were sharing its runner.

## What Changes

- In `.github/workflows/release.yml`, select the terminal app and all package
  tests on separate Ubuntu workers using native mise addresses. Leave the
  local `mise run test` aggregate unchanged.
- Check that the matrix covers the complete test aggregate in the delivery
  workflow contract and update `docs/release.md`.

## Impact

One additional Ubuntu worker per Release. Keep the 60-minute limit on each
worker, the native secret store, all package-owned setup and the same
pre-version gate. No new credentials, publishing permissions or PR jobs.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
