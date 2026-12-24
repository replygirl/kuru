# Proposal

## Why

The attribution check counts state-only revisions for reports. Reports now commit the state and timeline sample together, so the check sees eight legitimate runtime markers and reports zero actor writes.

## What Changes

Check the writer for each report checkpoint independently of runtime tool markers. Match the resulting identity set against note writers and inspect each actor’s recorded timeline sample on the same admitted turn.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

Only the existing runtime test for writer attribution changes. The session-scoped memory provenance and private state contracts remain correct. No schema, protocol, prompt or runtime behavior changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
