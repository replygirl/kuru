# Proposal

## Why

A permission record read in Ubuntu job 160702228403 saw a busy lock immediately after a failed update. The store drops its lock file at scope exit, but an inherited Unix descriptor can keep the same lock alive. The MCP catalog cache uses the same release pattern.

## What Changes

Wrap a successful nonblocking exclusive acquisition in an owner that unlocks before closing. Hold it through verification and the existing operation in the private trust and grant stores and MCP catalog cache. Keep refusal under real contention.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The platform filesystem API gains a scoped file lock. The app trust helper returns it to existing callers including the permission store. MCP catalog load and save share the same mechanism. No record, authorization, service lease, spawn gate or retry behavior changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
