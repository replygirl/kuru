# Proposal

## Why

An independent review of #417 confirmed six more defects, in who takes part in a turn and what reaches the speaker. One affects every built-in mode: a relationship that speaks receives a long draft from a member cut to about a sixth of its documented share as soon as the draft contains ordinary line breaks. The others need a mode that declares a shortlist, inner sets or unit events.

- Addressing one part directly counts as a missed decision for all the others. Under a return rule this can leave nobody to choose, and the turn fails.
- A member invited by a new relationship drafts from its waiting mail alone, without the person's request.
- A new unit's received contributions are filed under its history location. After a memory layout change they cannot be found, and its requests fail.
- A contributor whose draft does not fit is left out without a trace.
- A relationship between units of the same inner set is treated as an outsider to its own members.

## What Changes

- A clipped draft fills its share whatever characters it contains.
- Only real shortlist decisions count as misses.
- An invited member receives the request first and then its mail.
- Received contributions are filed under the unit's own identity.
- The turn record and activity name each contributor whose draft did not fit.
- A relationship reaches what all of its members reach.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-dispatch`: states what an addressed turn, an invited member and an omitted contribution mean.

## Impact

`packages/kuru-runtime` participation, selection, routing and unit records, and the terminal's activity line. The new location of received contributions needs no migration, because no release has written the old one. Existing limits of 8 KiB per draft and 32 KiB in all are unchanged.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
