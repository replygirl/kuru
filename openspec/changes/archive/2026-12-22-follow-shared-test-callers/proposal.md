# Proposal

## Why

A shared Rust function can change a test in a different package even when the test's own source is unchanged. The package-only plan cannot see that connection.

## What Changes

- Extend the delivery package's PR scripts and caller discovery to follow identifiable references across crate boundaries in the proposed merge.
- Exercise unchanged consumers, mixed edits, ambiguous references and private test fixtures in repository validation. Document the detection limits.

## Impact

The PR plan can schedule additional package tests on the existing hosts. Required checks, credentials and full CI on main remain unchanged.

## Operational surface

Use Git objects at the checked merge and its parent for detection. Emit only known package addresses and validated libtest names. Fail if detection fails.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
