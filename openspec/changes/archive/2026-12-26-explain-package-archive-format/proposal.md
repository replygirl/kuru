# Proposal

## Why

Some tar writers emit per-file extension records that Kuru refuses. The guide gives no portable packing recipe and the existing negative assertions can succeed for unrelated reasons.

## What Changes

Explain how to produce a plain gzip-compressed ustar archive, surface actionable context on format failure and assert the actual reason before review in both rejection tests.

## Capabilities

### Modified Capabilities

## Impact

Package import diagnostics, CLI fixtures and the public packages guide. Source validation, supported formats and permission boundaries are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
