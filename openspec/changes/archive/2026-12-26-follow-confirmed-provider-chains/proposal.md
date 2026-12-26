# Proposal

## Why

A configured service can explicitly reject an actor's request after retries. People who have chosen an alternative need to finish that turn without silently changing recipients, losing their actor's context or repeating accepted work.

## What Changes

- Allow a short ordered `provider_chain` of provider and model selections. Validate literal endpoints when loading, then check approved references before activating any entry. Keep OpenAI subscription and API-key service destinations separate.
- Use a chain only when its first entry matches the person's effective actor choice. Confirm each new destination through the existing project decision. An eligible rejection may move the actor, while a refusal or an uncertain response ends the attempt.
- Preserve one total send ceiling across connector retries, key pools and replacement providers. Keep the selected replacement for that actor for the rest of the operation, including its live tool receipts.
- Show each move and attribute usage to the actual service. Rebuild the request using the admitted actor's private history and destination grants once per candidate.

## Capabilities

### New Capabilities

### Modified Capabilities

- `configuration-schema` checks chain entries and route separation.
- `workspace-trust` binds the ordered routing authority and approved references.
- `provider-tools` sets movement, continuity, safety and accounting rules.
- `chat-harness` displays moves and asks before sharing.
- `headless-run-stream` preserves explicit refusal and reports the chosen route.

## Impact

Core configuration, its public schema, runtime dispatch and context handling, connector fixtures and terminal session reporting. The existing attempt ledger, project decisions and private protocol remain compatible. No new dependency.

## Surfaces

- [x] interactive — local recipient review and movement notices
- [ ] deploy
- [x] integration — native provider endpoints
- [x] agent-behavior — explicit alternatives for a selected actor
