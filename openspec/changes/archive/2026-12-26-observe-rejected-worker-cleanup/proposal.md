# Proposal

## Why

A suspended Windows probe asserted only a launch error, which cannot prove termination. The MCP close race exercised the drain helper directly, leaving the worker exit path untested.

## What Changes

Observe empty EOF on a real inherited pipe after failed Job assignment in the security probe. Race queued closes against a rejected stdio worker through Rpc::spawn_held while the caller stays alive. Bound both observations.

## Impact

Only the Windows security probe fixture and connector RPC tests change. No hosted credential, network, command policy or shipping lifecycle changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
