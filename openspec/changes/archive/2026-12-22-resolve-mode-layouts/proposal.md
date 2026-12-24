# Proposal

## Why

A mode can declare how it consolidates memory, yet note commands and some private reads still assume one fixed suffix. Changing where an identity records its history could strand earlier notes and summaries or admit private rows under the wrong authority.

## What Changes

- Resolve a checked pair of locations for each part and relationship. Keep transcript and runtime state keys fixed.
- Carry existing rows to a changed layout on the checked writer, with one versioned move before use and explicit refusal when a stored owner has no destination.
- Let a declared part revise its own current note under a checked visibility grant. Preserve historical wording and default to no revision or correction notification.
- Bind both operations to the private memory service's authenticated protocol and existing mutation receipts. Verify the changes against real Dolt and recorded requests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-visibility-memory` — private location declarations, validated moves and note revision.
- `durable-notes-inspection` — inspect the active location for the selected mode.
- `versioned-memory` — retain exact single-row deletion under alternate layouts.

## Impact

The core policy, memory facade, service protocol, storage transaction, actor and harness use the same layout. The service minor changes with the pinned request contract. Existing stores use the reference layout without a schema migration. Built-ins keep their prompts and tool offers. No dependency, installation or user command changes.

## Surfaces

- [ ] interactive — no new terminal gesture or command
- [ ] deploy — no deployment change
- [ ] integration — no third-party API change
- [x] agent-behavior — conditional note authority, tool offers and selected input
