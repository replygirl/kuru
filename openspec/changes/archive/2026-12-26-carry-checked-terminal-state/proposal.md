# Proposal

## Why

Terminal and CLI paths sometimes reach for optional state with an assertion after a prior check. Carrying the validated input or borrowing its owner once makes the dependency explicit and preserves cleanup when authority changes.

## What Changes

- Keep routed commands, staged exports and invocation signals tied to their owning branches.
- Bind pending requests before awaiting them. Retain interactive terminal ownership through restoration.
- Project rows, history pages and composer edits from checked elements while preserving their existing boundaries.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Internal to `apps/kuru-tui` including CLI delivery, user approval, headless observation and terminal presentation. Existing command syntax, trust policy, input handling, cancellation, headless events, terminal frames and private export guarantees remain unchanged.

## Surfaces

- [x] interactive — existing headless and terminal contracts
- [ ] deploy — no release or process topology changes
- [x] integration — checked terminal events and private export publication
- [ ] agent-behavior — no prompts or new actor behavior
