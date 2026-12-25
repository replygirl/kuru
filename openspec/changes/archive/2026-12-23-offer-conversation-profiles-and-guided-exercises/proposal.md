# Proposal

## Why

The same equal peers can approach different conversations in different ways.
Today the shared register is fixed in the engine. A person also needs to
know exactly when a guided exercise is in effect, what it asks of them and
how to stop it, even during a response.

## What Changes

- Give the current wording the stable name `default` and allow a person to
  select reviewed Markdown profiles between turns. Retain the session's
  choice and the project's preference for future sessions.
- Let modes describe bounded exercises. Record explicit opt-in, progress,
  completion, the work limit, mode changes and voluntary exit. Keep the
  current step visible with the exit command and key.
- Keep all built-ins free of exercise content. Preserve existing role prompts,
  grants, private history, routing, tool permissions and non-clinical wording.

## Capabilities

### New Capabilities

- `conversation-profiles` covers selection, lifetime, guided steps and exit.

### Modified Capabilities

- `workspace-trust` adds reviewed repository profile sources.
- `mode-policy-contract` validates a mode's voluntary exercises.

## Impact

Core owns checked profile discovery, declarations and preference types.
Runtime owns the session record, typed events, shared instructions and
exercise transitions. The terminal owns the registry, indicator and controls.
Use existing checked JSON records, cancellation, journal and publication
boundaries. Older sessions open with today's behavior. No new endpoint,
dependency, model calls, table or migration is needed. Update the contributor
contract and usage, interface, configuration and frameworks documentation.

## Surfaces

- [x] interactive — commands, active register and always-visible exercise exit
- [ ] deploy — unchanged
- [ ] integration — unchanged
- [x] agent-behavior — selected conversation text and one active step
