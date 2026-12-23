# Proposal

## Why

Ubuntu job 158763595812 aborted in the Git planner regression when its async test exhausted the default thread stack. The selector should remain testable on the stock worker.

## What Changes

- Keep process capture in the planner fixture in `packages/kuru-delivery/tests/repo_validation.rs` off the caller's stack, matching the neighboring runner test.
- Preserve the real Git diffs, deletion and full-package cases, bounded output, deadlines and assertions.

## Impact

This affects one test fixture. Production selection, native matrix, coverage, runner limits and hook behavior stay unchanged.
