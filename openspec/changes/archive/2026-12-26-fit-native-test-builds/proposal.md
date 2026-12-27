# Proposal

## Why

[Windows coverage partition 6](https://github.com/replygirl/kuru/actions/runs/52040726343/job/160912531159)
hit the test deadline during passing cases. Its partial cache required 123 compilations,
including the runtime size optimization needed by the instrumented Linux CLI.

## What Changes

- In the delivery CI partition runner, use the faster runtime test setting on
  macOS and Windows for both inventory and execution. Keep the Linux setting.
- In `.github/workflows/native-tests.yml`, account for cold builds and test
  progress on those hosts while keeping a single deadline and the cleanup reserve.
- Check the invocation and workflow contracts and document measured timings.

## Impact

The CI and release workflows share this test job. No additional runners,
secrets, product changes, exclusions or relaxed coverage and size limits.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
