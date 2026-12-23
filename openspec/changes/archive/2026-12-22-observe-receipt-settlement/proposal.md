# Proposal

## Why

After a reply goes missing, the owner can see the original handler
finish successive SQL steps. Today a shared countdown can expire during
those steps, or leave too little time to verify the durable result.

## What Changes

- Follow progress from the original registered workers while an outcome
  query awaits settlement. Report only real advances on the querying
  attachment and retain the client's ability to disconnect promptly.
- Give each exact receipt probe and guarded lookup its own silence check.
  Preserve early positive proof, unknown results and all mutation fences.

## Capabilities

### New Capabilities

### Modified Capabilities

- `durable-service-receipts` follows exact registered work and reads proof after settlement.

## Impact

Local memory service dispatch, tests and memory guides. Uses the same
unreleased protocol 2.2 progress feature and stable typed outcome replies.
No new wire variants, SQL changes, configuration, external service,
additional runtime or persistent data.

## Surfaces

- [ ] interactive — existing outcome messages
- [ ] deploy — no new service topology
- [x] integration — authenticated local request progress and Dolt receipt evidence
- [ ] agent-behavior — no model or prompt changes
