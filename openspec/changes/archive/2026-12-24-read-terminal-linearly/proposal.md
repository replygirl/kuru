# Proposal

## Why

A screen reader or a terminal without screen addressing cannot reliably follow the full-screen conversation. People need the same speaker names, working choices, memory and permissions with each result announced in order.

## What Changes

- Offer `--plain`, `KURU_PLAIN` and a personal `ui.plain` preference. Print the source at startup, use terminal scrollback and retain an editable prompt.
- Deliver newly settled items and bounded selected-speaker summaries once. Keep focus-aware signals, omit animation and disable terminal decoration.
- Number decision and picker choices. Translate answers through the current session's existing actions, including protected tool and trust reviews.
- Document the experience and exercise it through native terminal fixtures.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-accessibility` — linear conversation, choice handling and restoration.
- `configuration-schema` — personal display selection and invocation precedence.

## Impact

`apps/kuru-tui` owns the interaction and native acceptance tests. `packages/kuru-core` captures the personal preference. `packages/kuru-runtime` offers an opt-in bounded copy of the existing visible preview per speaking request, independent of settled private records. Update the interface, configuration references and published schema. No new protocol, persisted conversation format, provider behavior or permission authority.

## Surfaces

- [x] interactive — terminal startup, line editing, conversation and decisions
- [ ] deploy
- [x] integration — terminal modes and published configuration contract
- [ ] agent-behavior
