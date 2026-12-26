# Proposal

## Why

Kuru stores a subscription sign-in as a private JSON file. Existing native OAuth support already checks the operating system's item identity, stages large records in generation-bound pieces and reconciles interrupted publication. Reusing that code requires an independent service, a distinct decision for a host without a credential facility and enough capacity for every valid sign-in.

## What Changes

- Add a fixed ChatGPT service to the native credential boundary, with exact account access and typed absence, locked, denied and unavailable outcomes. A probe must not prompt to unlock a desktop.
- Share the private connector code for checked generation manifests across MCP and the subscription service. Preserve the existing MCP service, encoded bytes, limits and no-file policy.
- Check native support using synthetic records and isolated Kuru fixture services. The next change connects the authentication lease, file migration and status surfaces.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `native-secret-storage` — add an isolated, generation-checked subscription credential family and name native capability and access failures.

## Impact

The work touches `kuru-platform`, `kuru-connectors`, the workspace dependency pins, the native-secret-storage spec and focused tests. No public command, sign-in, configuration, provider dispatch, project storage or update behavior changes in this step.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native credential items and checked multipart records
- [ ] agent-behavior
