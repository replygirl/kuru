# Proposal

## Why

Replaying the parts panel change found 298 local tests, including a palette expectation. An unchanged terminal test called a helper that sent the affected command and expected the composer to stay open. Its name was absent from the plan.

## What Changes

- Extend exact rendered label matching in `packages/kuru-delivery/support/pr-impact.awk` through file-local test helpers.
- Exercise the delivery selector on unrelated and colliding names and document the scope in `docs/development.md`.

## Impact

Existing filters can gain callers of matching helpers. Keep owner fallbacks, existing jobs, required checks, secrets, main coverage and product code unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
