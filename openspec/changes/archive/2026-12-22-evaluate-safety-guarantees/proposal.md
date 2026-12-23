# Proposal

## Why

A passing prompt snapshot cannot show what a part actually received in a
turn. Contributors need evidence that distress, requests for flattery,
dependency language and a sensitive disclosure get the same treatment as
ordinary input, including the same rules for retention and removal.

## What Changes

- Specify the existing peer preamble, private-history separation, ordinary
  handling and disclosure lifecycle in one safety capability.
- Exercise complete scripted turns through all four built-ins and a pool
  with a dream-authored peer. Check request captures, events, presentation,
  storage and explicit removal.
- Use the existing library test, coverage and partition paths. Offer a
  separate ignored run for a person to judge replies from their own Kuru
  sign-in.
- Document what the checks can establish and where human judgment begins.

## Capabilities

### New Capabilities

- `safety` — observable guarantees across synthetic scenarios, shared
  behavioral evaluation and the separate opt-in human review.

### Modified Capabilities

None.

## Impact

The new test module in `apps/kuru-tui/src/ui` can use public runtime and
memory methods and the actual session exporter. Update `docs/development.md`.
Preserve shipped prompts, role digests, permissions, storage formats, event
types, mode goldens, task ownership and the normal CI graph. No production
dependency or migration is needed.

## Surfaces

- [x] interactive — exercise the existing terminal presentation and an explicit contributor-only live review.
- [ ] deploy — retain the current coverage and CI topology.
- [x] integration — the optional test uses Kuru's native sign-in and provider.
- [x] agent-behavior — observe request composition, mode routing and output without changing them.
