# Proposal

## Why

When the selected release has no matching Windows archive, the updated mise checks additional GitHub tag spellings. The loopback fixture rejects the probe before the client can exhaust its alternatives.

## What Changes

- Return a missing tag response for the pinned client's exact fallback requests in `packages/kuru-delivery/tests/support/mise_acceptance.rs`.
- Verify the missing target still fails installation and cannot be selected. Preserve all checks for unexpected traffic and credentials.

## Impact

Only the native Windows installer and staged candidate fixture change. Real releases, network permissions, production code and ordinary installs are unaffected.
