# Proposal

## Why

A part can read a known web page but has no way to find a source for a question. People using a ChatGPT subscription need a separate, permissioned search whose request, source evidence and usage remain attributable to the acting part.

## What Changes

- Add a native `web_search` function for eligible subscription requests. Ask for permission by default and honor rewrites and explicit denials before sending the query.
- Run a separate hosted search containing the checked query alone. Require evidence of a completed search, project bounded redacted results with source links as untrusted data and report fixed local failure categories.
- Charge the call to the acting part's tool budget and the existing provider usage ledger. Preserve normal tool events, cards, hooks, replay and CLI denials.
- Clarify the existing foreground inactivity rule in the same tool contract. Background jobs retain native cleanup and separate stream limits across turns.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` defines the offer, transport isolation, safe source handling and tool permission boundary.
- `context-usage-accounting` binds the additional hosted request to the same session and actor.
- `tool-cards` presents the checked search result and source addresses within the usual visibility rules.

## Impact

Core permission selector and schema, connectors, runtime tool dispatch and usage observation, CLI and terminal tool display, fixtures and public documentation. No new provider, fetch behavior, API key, direct network client, third-party search integration, stored credential, backend dependency or private schema change. No hosted actions on ordinary actor requests.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
