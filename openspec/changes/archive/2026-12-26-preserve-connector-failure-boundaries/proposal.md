# Proposal

## Why

Connector code rechecks private invariants with panic sites even where a fallible path already exists. The audit must preserve ordinary requests, approvals, file publication, stream redaction and source limits while carrying proof of those checks forward.

## What Changes

- Retain checked values in request credentials, permission results, file mutations and bounded stream projection.
- Return impossible transitions through the existing refusal, cancellation or uncertain-result path.
- Check indexing on responses, tools, shell output and untrusted file bytes, and keep test-only faults isolated.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The implementation stays in `kuru-connectors` with focused fixtures. No new provider requests, client flags, approved operations, hook trust, target roots or external dependencies. Existing prompt contents, successful effects and error redaction stay unchanged.

## Surfaces

- [ ] interactive — existing displays
- [ ] deploy — no deployment changes
- [x] integration — preserve authenticated requests and protocol envelopes
- [x] agent-behavior — preserve observed tool results and approval sequencing
