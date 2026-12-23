# Proposal

## Why

The interactive dream command still prints a serialized report and undo replies with one fixed sentence. People need to see what changed, which proposals failed, what a correction leaves in place and whether a decision actually reached memory.

## What Changes

- Add a read-only `/dreams [BRANCH]` panel of live records and selected open candidates. Keep a draft intact when opening it from inspection.
- Show `/dream` results in readable form after automatic publication. Offer one explicit confirmation before whole-dream rejection or compensating undo, including interactive `/undo-dream`.
- Accept only on a separate action over the inspected validated candidate. Resolve lost replies by checking the original decision.
- Cover native terminal actions, persistence, unavailable evidence and automatic publication. Update the user guides.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `command-registry` registers interactive dream review and its busy handling.
- `dream-review` adds the human-facing screen and action safeguards to the checked runtime decisions.

## Impact

Changes TUI routing, rendering, tests and docs. Makes existing deterministic runtime pause points available to native fixtures through a test-only feature. Keeps the command-line lifecycle, memory schema, wire protocol, provider and ordinary automatic promotion unchanged.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
