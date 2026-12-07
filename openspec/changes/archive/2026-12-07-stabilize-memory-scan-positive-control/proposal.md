# Proposal

## Why

The stopped-store privacy scan failed to find its random inline positive control in hosted macOS CI. The fixture checked self-repeats only, leaving per-run compression variability and marker boundary matches uncontrolled; the failure does not identify a privacy leak or prove the exact compressed-byte cause.

## What Changes

- Replace the two random markers in `packages/kuru-memory/src/store/engine_contract_tests.rs` with deterministic uppercase markers with three-byte guards on both sides; assert four-byte run uniqueness across both complete guarded values.
- Assert that fixture invariant and retain the full inline namespace positive control, instance controls, and all host-path and secret scan assertions for the source and served copy.

## Impact

Test fixture and its comments only; no product, scan implementation, workflow, dependency, or privacy guarantee changes. Focused native engine verification covers both stopped data trees.
