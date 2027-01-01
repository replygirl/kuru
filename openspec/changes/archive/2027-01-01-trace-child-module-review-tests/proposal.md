# Improve test selection across Rust module boundaries

## Why

The local method trace missed both the direct parser check and a forwarding request in `choices/tests.rs` when the permission report changed `choices.rs` alongside a comparison test. On the same diff a private helper in a test-only module matched unrelated tests across the runtime through labels such as “peer” and “note”.

## What Changes

- Extend the existing receiver trace in `packages/kuru-delivery/support/pr-impact.awk` to the edited module's immediate subdirectory.
- Identify private test modules in the library root through `pr-impact.sh`. Keep simple match labels in private test helpers local to that subtree. Preserve wider searches for product code, shared helpers and unclear cases.
- Cover direct and forwarded calls, unrelated directories and fallback in the repository fixture. Document the boundary in the development guide.

## Impact

Only the supplemental method and label matches change. Keep the existing runner policy, secrets, required checks and full-suite fallback.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
