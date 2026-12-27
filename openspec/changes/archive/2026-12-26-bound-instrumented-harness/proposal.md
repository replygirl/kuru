# Proposal

## Why

Ubuntu CI job 160868200686 on the shipping lint change built a 271,621,672
byte instrumented Kuru with test debuginfo already disabled. The install
fixture rejected that input before the offline conversations could run
because its private copy limit is 268,435,456 bytes. More gateway and
provider code is added on subsequent branches.

## What Changes

- Measure extending the existing per-package test optimization to code
  linked into the CLI. Choose the smallest change that restores headroom.
- Verify the existing instrumented installer and updater, including the
  independent private copy, and document the test compile trade-off.

## Capabilities

### Modified Capabilities

## Impact

Cargo test code generation, the selected library's ordinary test task and contributor guidance. Keep debug assertions,
overflow checks, coverage instrumentation, source identity and copy checks,
release settings and archive limits unchanged.

## Surfaces

- [ ] interactive
- [x] deploy — actual installation and replacement exercised in CI
- [ ] integration
- [ ] agent-behavior
