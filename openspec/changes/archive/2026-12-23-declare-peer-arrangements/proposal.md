# Proposal

## Why

An authored order currently breaks a tie between speakers. A mode cannot
reserve another group until a failed attempt, vary access across a region
or say how one current activation affects another without sending a message.
Those choices belong in the same checked mode contract as unit kinds.

## What Changes

- Declare an order of opportunities, regions and directed links. Check
  distances, strength, permitted transitions and references at resolution.
- Make automatic recruitment follow that order with a declared return.
  Existing explicit targets, eligibility, grants and work budgets still apply.
- Use the current turn's evidence for bounded changes of activation and
  completed conversation events for saved changes of strength. A declaration
  can include the person, a group or surroundings as an outside party.
- Explain applied rules in typed events, document the declarations and test
  isolated fixture modes. Keep the built-in modes unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` — pure, independent declarations with named refusals.
- `mode-policy-dispatch` — ordered opportunity and bounded delivery.
- `peer-cognition` — coupled activation and recorded outside contact.

## Impact

Core adds policy data and validation. Runtime applies them in the existing
turn loop and keeps a bounded, optional checkpoint in session state. The app
projects human-readable activity and the docs describe the new semantics.
Existing sessions with no such checkpoint keep their behavior. No database
or service migration, provider change, dependency or new command is planned.

## Surfaces

- [x] interactive — terminal activity and headless event display
- [ ] deploy — no deployment change
- [ ] integration — no external service change
- [x] agent-behavior — recruitment, delivery and speaking inputs
