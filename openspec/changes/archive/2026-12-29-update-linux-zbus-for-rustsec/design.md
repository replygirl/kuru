# Design

## Context

The adapter and the noninteractive Linux client share a D-Bus transport. The previous patch for RUSTSEC-2026-0724 still leaves the selected version affected by RUSTSEC-2026-0740.

## Decisions

Use the current stable 6.x release covered by the new fix, keep the exact workspace pin and limit lockfile changes to its dependency closure. Verify the original failure and the patched resolution with the same advisory database.

## Integration contract

`kuru-platform` continues to use `zbus-secret-service-keyring-store` for native entries and `secret-service` with its existing D-Bus connection for encrypted noninteractive operations. Both must resolve the same patched client. Account identifiers, encryption, error mapping and the conditions for file fallback stay unchanged.

## Risks / Trade-offs

A host-only test on macOS cannot exercise Linux D-Bus. Inspect both Linux dependency graphs locally and use the existing Linux jobs with an isolated Secret Service for runtime evidence.
