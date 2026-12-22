# Proposal

## Why

Every stacked change currently starts the entire native, coverage, installation and release-update matrix. Repeated checks of unchanged packages are queuing for hours, delaying useful feedback and integration.

## What Changes

- Keep the complete `.github/workflows/ci.yml` run on the latest main push and on merge groups. Run a read-only `.github/workflows/pull-request.yml` job against each proposed merge.
- Select package and repository checks from the actual diff with the existing mise tasks. Include deletions, both sides of moves and shared build inputs. Scope hk pre-push checks and avoid redundant compilation.
- Exercise the selection logic and document the distinct checks.

## Impact

The required `ci-gate` and title checks remain. The full 95% coverage, native platform, update and release gates remain intact. No new secret, permission, installed dependency or publishing path.

## Surfaces

- [ ] interactive
- [x] deploy — CI and local checks
- [ ] integration
- [ ] agent-behavior
