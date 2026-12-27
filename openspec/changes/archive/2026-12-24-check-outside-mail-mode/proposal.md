# Proposal

## Why

The served `remember` operation looks up the selected session mode only among shipped registrations. A reviewed file mode in a new workspace or retained MCP conversation can therefore cause a panic before the outside delivery check finishes.

## What Changes

Resolve the selected mode through its reviewed invocation catalog. Check the selected composition, membership and recipient storage before new effects. Report unavailable or stale definitions through the ordinary failure path and keep matching prior acknowledgements independently recoverable.

## Capabilities

### New Capabilities

### Modified Capabilities

- `served-mcp-tools` — resolve outside mail against the selected reviewed mode and retained membership

## Impact

The runtime owns delivery and its existing isolated fixtures. No wire, storage, authentication or tool permission changes. The protocol guide will describe recovery for unavailable mode definitions.

## Surfaces

- [ ] interactive — no terminal change
- [ ] deploy — no workflow or topology change
- [x] integration — served MCP mail
- [x] agent-behavior — private history recipient selection
