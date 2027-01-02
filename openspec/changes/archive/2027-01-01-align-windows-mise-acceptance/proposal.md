# Proposal

## Why

Mise 2027.1.0 fills an absent Windows PATHEXT before resolving commands. The native Windows fixture still expects the former lookup failure.

## What Changes

- In `packages/kuru-delivery/tests/support/mise_acceptance.rs`, require the exact installed Kuru version with no PATHEXT and check lookup rejection with a nonempty list that excludes .EXE.
- Keep the explicit fixture environment, archive digest, path containment and activation checks.

## Impact

The existing Windows integration and staged release tests run one additional local version lookup for the first valid archive. Production launch policy and workflow selection stay unchanged.
