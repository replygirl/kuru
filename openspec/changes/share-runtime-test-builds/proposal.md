# Proposal

## Why

Linux used a smaller runtime in coverage builds to fit a private compiler copy under its old 256 MiB bound. That bound is now 1 GiB, and the extra Cargo profile forces test tasks and the partition runner to override it elsewhere.

## What Changes

- Drop the test-only runtime size override in `Cargo.toml` and the compensating arguments in the runtime and TUI mise tasks.
- Use the same Cargo test profile for inventory and execution in the delivery coverage helper. Retain package selection and real runner checks.
- Update the npm task check and contributor guidance.

## Impact

Native test compilation only. Keep test selection, instrumentation, debug checks, the 95% line gate, required jobs, workflows, secrets and the shipping binary unchanged.

## Surfaces

- [ ] interactive
- [x] deploy — test and coverage compilation
- [ ] integration
- [ ] agent-behavior
