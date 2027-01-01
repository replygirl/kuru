# Proposal

## Why

The automatic permission reviewer could see an ambiguous operation, classify a protected shell command, or return an obsolete result after the user changes settings. Incomplete measurements could also look like final token usage.

## What Changes

Keep tool family and dispatch operation distinct, defer ambiguous shell syntax and protected names to a human, and commit decisions against the settings that were reviewed. Treat partial measurements as unknown.

## Capabilities

### Modified Capabilities

## Impact

Connector permission evidence, tool dispatch, shell checks, review history and their regression fixtures. Existing rule and manual approval behavior stays intact.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Tool host and review session
- [ ] agent-behavior
