# Proposal

## Why

The instrumented test build cannot tell whether an optimized executable with new bundled assets still fits the archive budget of installed updaters. A local release preview exceeded the expanded ceiling even though its compressed package would fit.

## What Changes

- Select a native packaging batch in `packages/kuru-delivery/support/pr-checks.sh` when release settings or bundled engine or speech assets change. Keep unrelated PRs on their existing checks.
- Build and package the host executable in `.github/workflows/pull-request.yml`. Cover the planner in delivery tests and document the choice in the development guide.

## Impact

The existing read-only checks matrix and required gate include the selected packages. No new secret, artifact publication, release job or coverage change.

## Surfaces

- [ ] interactive
- [x] deploy — PR checks
- [ ] integration
- [ ] agent-behavior
