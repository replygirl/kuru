# Proposal

## Why

Changing conversations within one terminal leaves the previous session's unrestricted-shell review consent and history in memory. An incoming tool approval can also hide the review panel while unhandled keystrokes still reach its private editor or confirmation. A queued request can be sent for review to a destination selected after submission.

## What Changes

- Retire the prior review session when selecting a different conversation, preserve only checkout preferences and dismiss stale choices.
- Route input to the active decision while a prompt covers the permissions panel. Require the confirmation to be visible again before accepting it.
- Bind the local review recipient to the submitted ticket. Leave a pending action for human approval when the recipient has changed.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The terminal's session selection, private queue, permission controls, keyboard dispatch, regression fixtures and permission documentation change. The storage format, provider policy and command spelling stay the same.

## Surfaces

- [x] interactive — rich and plain terminal
- [ ] deploy — no change
- [ ] integration — no change
- [x] agent-behavior — the selected reviewer is bound at submission
