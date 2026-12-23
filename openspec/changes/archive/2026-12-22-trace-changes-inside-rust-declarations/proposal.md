# Proposal

## Why

An edit inside a Rust type can be lost alongside a passing test change. A free helper such as `contains` can also select every method with the same name.

## What Changes

- Refine the declaration and caller walk in `packages/kuru-delivery/support/pr-impact.awk`.
- Cover mixed changes with real Git trees in the delivery workflow fixtures and describe the selection boundary in `docs/development.md`.

## Impact

Only computed PR test filters change. Existing hosts, jobs, required checks, secret access, hooks, time limits and full main runs stay the same.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

## Operational surface

The existing pull request workflow runs Bash and awk from the proposed merge. Roll back the selector and its fixtures together if a required caller is lost.
