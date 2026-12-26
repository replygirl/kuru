# Proposal

## Why

Two valid provider configurations can fail when combined. The Messages adapter originally expects one credential, while the newer routing layer passes an explicit ordered pool, can select a part’s provider independently and distinguishes rejected attempts from interrupted streams. A mismatch here could charge or expose a request to the wrong recipient.

## What Changes

Bind the existing Messages transport to the same authorization, key selection, attempt and continuation rules as the other API routes. Preserve its separate key and version headers, cache accounting and signed, private continuation. Combine the usage decoders without losing historical compatibility.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

This is an integration fix within the existing provider, model catalog and usage contracts. It reconciles configuration, connector dispatch, accounting, terminal reporting, documentation and their native fixtures. No additional service, credential source or configuration field.

## Surfaces

- [x] interactive — command, diagnosis and cost output
- [ ] deploy
- [x] integration — provider HTTP and accounting boundaries
- [x] agent-behavior — part routes and tool continuation
