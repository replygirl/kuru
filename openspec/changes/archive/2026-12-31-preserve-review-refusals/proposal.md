# Proposal

## Why

A refusal can be presented as ordinary text by a completion adapter. A refusal containing the exact string ALLOW must never count as authorization. Trailing slashes also make a valid Responses route disagree with its own transport identity.

## What Changes

Preserve refusal status at the isolated review boundary for streaming and terminal responses. Use the same base URL normalization when constructing and comparing recipients.

## Capabilities

### Modified Capabilities

## Impact

Connector provider adapters, isolated review and their contract tests. No change to regular conversation text or user configuration.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — OpenAI and compatible inference transports
- [ ] agent-behavior
