# Proposal

## Why

A service may explicitly reject an inference request before accepting work. A person who has arranged several API keys for that service should be able to choose the permitted order and see what happened to each attempt without exposing credentials.

## What Changes

- Permit an ordered pool of credential variables inside one API connection and include it in the existing workspace review.
- Use another configured key only after an eligible HTTP rejection exhausts the current key's retries. Keep tool continuations on the issuing credential and count all sends against one bound.
- Record outcomes beside attempt times and include configured providers and their results in the existing cost report.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `configuration-schema` validates one bounded source of credentials per connection.
- `workspace-trust` reviews every member and the order of a configured pool before access.
- `provider-tools` recognizes eligible rejections and enforces retry, credential and private exchange boundaries.
- `context-usage-accounting` shows outcomes from the recorded route in the existing cost view.
- `project-memory-service` retains attempt settlement through the checked private protocol.

## Impact

Kuru core configuration and schema, providers and dispatch, actor timing, usage ledger and private service protocol, terminal cost report, guides and isolated native fixtures. The private protocol advances to 2.42. Existing configuration and records need no migration. Provider changes between connections and user assignments are separate work.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
