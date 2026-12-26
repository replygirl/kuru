# Proposal

## Why

A matched JSON-RPC tool error currently throws away a working connection and prevents calls to sibling tools. A peer that permanently forbids session deletion can also block every later attempt at discovery.

## What Changes

Keep the checked transport available on a well-formed tool refusal, while continuing to report failure and allowing no automatic replay. Report a rejected HTTP retirement once and let a later discovery open a fresh session. Keep transient and unconfirmed cleanup retryable.

## Capabilities

### Modified Capabilities

## Impact

The MCP request, routing and HTTP retirement paths in kuru-connectors and their fixtures. No dependency or storage changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
