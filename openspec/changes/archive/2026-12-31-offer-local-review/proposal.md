# Proposal

## Why

People using any provider should be able to keep permission decisions on their own computer and avoid additional API usage. The optional reviewer needs a visible invitation, a deliberate download and a clear way back to manual approval when it is missing.

## What Changes

- Offer the offline reviewer once per model revision in interactive chat. Keep startup usable offline and leave the weights out of Kuru.
- Show approximate size, source, limitations and privacy before a user chooses to install. Keep progress, cancellation, repair and removal available in the permissions panel and plain text.
- Reuse the verified reviewer with the existing per-checkout preference, rule order and history. Never send a local decision to another reviewer behind the user's back.

## Capabilities

### New Capabilities

### Modified Capabilities

- `automatic-permission-review` — discover, install and use the optional reviewer across providers.

## Impact

Terminal session state, private permission preferences and model storage, command help, tests and user documentation. Reuses the connector's pinned distribution and CPU inference API. No account, release, migration or new dependency.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
