# Proposal

## Why

An independent review of #420 confirmed six defects in how a turn holds together once a mode declares consent, conflicts, coupling, ranked tiers or a public exchange. Five of them lose work or fail a turn that could have finished. No built-in mode on main declares these statements, so they show up only in modes that do.

- A consent request answered while a peer waits for its own tool results discards that peer's native tool continuation. Its results then reach the model as plain text, and some are sent twice.
- Recording an ending for a conflict replaces the running turn's roster with one another session changed. A peer archived there loses its draft or fails the turn.
- A link from a part that may not speak is ignored when the speaker is chosen, although the saved activation applies it.
- A public exchange checks the second speaker's place only after the first has answered. A missing place or a failed second request then discards the finished answer.
- When the tier that took over fails during its recovery, the healthy tier it replaced is not tried, and untargeted turns keep failing.
- Changes to the arrangement and conflict policies, named relationship kinds, blends and several prompts leave a mode's recorded version unchanged.

## What Changes

- A peer consultation stays outside the recipient's tool exchange. The recipient's next request carries its own continuation and each result once.
- An ending is recorded without changing the running turn's roster. The next turn loads the changed roster.
- Links read every live draft in the turn and adjust only the parts that may speak.
- A mode that names an ineligible second speaker is refused. A turn confirms the second speaker and reserves its place before the first speaks. If the second request fails, the first answer stands, and its label says who did not reply.
- Tiers that a recovery passed over can take a fallback once no later tier remains.
- The mode version covers those policies and prompts.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-dispatch`: states what a reply keeps when the second speaker of an exchange cannot answer.

## Impact

`packages/kuru-core` policy resolution, arrangement and version digests. `packages/kuru-runtime` requests, selection, participation and conflict publication. Every mode's recorded profile and prompt digests change once. No stored state changes shape, except that an unanswered exchange adds one optional field to its recorded presentation.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native tool continuation on the Responses transport
- [x] agent-behavior
