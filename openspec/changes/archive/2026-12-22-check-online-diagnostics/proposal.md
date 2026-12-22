# Proposal

## Why

Local authentication checks cannot prove that a provider accepts the current sign-in. People also need to check for a compatible update on demand without running inference, enabling notices, or changing their installation.

## What Changes

Add `kuru doctor --online` for one authorized provider catalog request and an independent host update check. Keep the default local report offline. Preserve human and JSON parity, redacted findings, trust checks and the existing exit code priorities.

## Capabilities

### New Capabilities

### Modified Capabilities

- `local-diagnostics` defines explicit network observation alongside the existing offline report.
- `update-notices` measures stalled reads on the shared manifest transport while retaining the interactive cache and consent rules.
- `public-documentation` explains the online option, disclosure and remediation.

## Impact

Touches read-only subscription inspection and model listing in connectors, update availability in delivery, CLI diagnostics, loopback fixtures and documentation. No new storage, credentials, background refresh or settings.

## Surfaces

- [x] interactive — CLI, JSON and human output
- [ ] deploy
- [x] integration — authenticated model catalogs and host release checksums
- [ ] agent-behavior
