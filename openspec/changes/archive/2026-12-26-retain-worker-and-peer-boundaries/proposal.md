# Proposal

## Why

Mixed modes can offer peer work while denying the consent step required to use it. Worker completion can leak a subscription transport, and a locally settled command timeout can abort an entire worker tree.

## What Changes

Align consent with the peer ceiling, return provider resources at worker completion and keep checked tool failures local. Show turn identity and creation order in worker listings and describe delegation limits.

## Capabilities

### Modified Capabilities

## Impact

Runtime consent and worker dispatch, subscription provider delegation, worker list presentation and user documentation. No change to stored identities, cursor limits or provider selection.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
