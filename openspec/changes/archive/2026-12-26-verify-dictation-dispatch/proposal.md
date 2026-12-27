# Proposal

## Why

A long recording can still be uploading when the catalog's one minute startup timer expires. A temporary refusal can also trigger another upload after a different process has replaced the login. Finally the connector discards otherwise useful hosted drafts containing line breaks or tabs.

## What Changes

Revalidate the selected login before each upload. Observe progress as the transport consumes a bounded request body and apply the provider startup silence window through the arrival of response headers. Keep slow but active response reads, cancellation, existing recovery budgets and the recording's original destination. Convert ordinary line and tab separators to spaces before validating the hosted draft.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` makes repeated transcription dispatch, progress and draft normalization explicit.

## Impact

The change affects only subscription dictation, its shared provider dispatch branch, synthetic HTTP fixtures and speech guidance. It adds no credentials, endpoints, permissions, storage or CLI settings.

## Surfaces

- [x] interactive — a hosted draft may contain paragraph breaks in the service reply
- [ ] deploy
- [x] integration — the existing subscription upload and retry boundary
- [ ] agent-behavior
