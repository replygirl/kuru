# Proposal

## Why

Changing just the current rows would leave all earlier revisions readable in Dolt chunks and their backups. Existing projects need a way to build a protected history before switching stores, with proof that the original revision references, branch lineage and outstanding writes still resolve.

## What Changes

- Build a fresh private history using the bundled engine and the checked sealed owner. Transform source rows before writing them and preserve retained branches and parent order.
- Bind logical revision references to the authenticated replacement and retain the original store's proof of accepted requests. Check independent backup and remap of the rebuilt graph.
- Keep this stage private. Publication, operator confirmation and interruption recovery follow once the graph can be verified without modifying the source.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sealed-project-memory` covers checked protected history construction.
- `versioned-memory` covers revision identities and reconciliation after sealing.

## Impact

The memory package owns the stopped-store transformation, checked identity and historical reads. This step introduces no user command, setting, protocol bump or automatic conversion.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
