# Proposal

## Why

The approved framework mappings use current work to invite peers and choose a voice. The common flow can already bound a discussion, but it cannot prefer a particular opening pair, favor a peer with unread mail or keep focus strictly as a tie breaker. Each seed also needs a recognizable way to address the task while its existing private record and instruction stay intact.

## What Changes

- Give every mode author an optional opening policy for a checked shortlist, including a cold start, request cues, a direct route and waiting mail.
- Support current bids with a reason, direct address before a bid, focus only on a fresh tie, and an optional change of voice before any reply text.
- Offer a short per-identity register within ordinary requests. Keep the existing shared prefix, user-selected conversation register and authored seeds.
- Distinguish the fully stated reference declaration from the built-in constructor so future mappings can choose each axis explicitly. Keep all shipped modes on their existing choices in this change.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` validates independent register, opening and current-turn choices.
- `mode-policy-dispatch` applies the choices within existing limits and private grants, including on an earlier session.

## Impact

Core declarations and pure decisions, runtime selection, invitation, session checkpoint, targeted fixtures and the policy author reference. A defaulted session preference contains only identities. The private protocol, storage schema, credentials, model routes, CLI and terminal are unchanged. No dependency or new built-in.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — ordinary actor instructions, scheduling and selection
