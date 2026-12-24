# Proposal

## Why

People can inspect or forget a note and still have no way to correct its wording. A correction should preserve the original in project history and tell the person which related material still reflects it.

## What Changes

- Add `kuru memory edit ID --note SEQUENCE --text TEXT` and a separate bounded `memory edits` read. Resolve one selected note under the same live identity rules as inspection.
- Give the terminal notes view distinct edit and forget actions without routing replacement text through the composer.
- Keep human and part revisions in one typed writer, with durable outcomes and a private owner notification only when the mode requests it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `durable-notes-inspection` — selected note editing, view actions, bounded edit provenance and owner notification.

## Impact

The memory writer, service contract, core visibility grant, runtime note resolution, terminal command and display, and command documentation change. The private service version advances for the typed author and history reply. Existing memory schemas and provider interfaces remain in place.

## Surfaces

- [x] interactive — provider-free command and in-terminal view
- [ ] deploy — no deployment changes
- [ ] integration — no third-party protocol changes
- [x] agent-behavior — mode-selected correction disclosure to the owning identity
