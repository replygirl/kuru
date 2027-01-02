# Proposal

## Why

Release spent 36 to 46 minutes repeating checks on five recent dispatches with successful main CI. In run 52546564710 another merge reached main during that wait and prevented the signed version commit.

## What Changes

- Replace the two source validation paths in `.github/workflows/release.yml` with a read-only check of the exact main push CI attempt and a concurrent fresh RustSec scan.
- Share `.github/actions/rustsec/action.yml` with `quality.yml`. Cache the pinned scanner independently of the temporary database and always run both advisory tasks.
- Exercise the delivery-owned CI lookup and the workflow dependencies in `packages/kuru-delivery`. Update the release and contributor guides.

## Impact

Only the CI lookup needs Actions read access. Preserve manual main dispatch, success of both prerequisites before planning, signed commit recovery, full quality on the selected version and all later checks and permissions. No publication or secret changes.

## Surfaces

- [ ] interactive — no application interface changes
- [x] deploy — release prerequisites and shared advisory job steps
- [x] integration — GitHub Actions run and job evidence
- [ ] agent-behavior — no changes
