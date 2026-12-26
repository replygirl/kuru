# Design

## Context

The existing actor loop batches calls from drafts, checks current offers and can deliver named mail to a later request. It retains actor histories and redacts private calls on external surfaces. Ordinary mail has no causal link between a question and an answer.

## Goals / Non-Goals

Keep the policy independent of any framework's terminology. Keep the turn allowance local to the existing dispatch loop. This mechanism cannot judge the truth of an answer, manufacture a reciprocal grant or force someone to reply.

## Decisions

- Declare a map of response kinds to eligible roles on an opening. A hard-coded set of roles would make this mechanism unavailable to other authored casts.
- Use one tagged tool for both actions. An opaque receipt travels to the named recipient only. The sender, request, return address and spend belong to the turn, since arbitrary argument fields and message text cannot prove correspondence.
- Give the recipient the original question and a fresh receipt in the result of the first crossed response when a repair was requested and permitted. Additional exchanges of mail to ask for clarification would consume a fourth round or require reserving budget ahead of normal work.
- Use the current checks at delivery, including the reverse path. An indirect relay must see only its intended wording. Never forward the question automatically or use a relay to bypass a hold.
- Keep the terminal marker until the turn ends, including when a new input changes the premise. Dropping the whole record on completion would permit another question within the same allowance.

## Risks / Trade-offs

- [A convincing fabricated receipt] → Compare the active actor and opaque value on every reply. Consume or replace the value before accepting another action.
- [An unavailable recipient or exhausted budget] → Leave the question unresolved. No further dispatch is guaranteed.
- [A policy change after an offer] → Apply ordinary batch admission again and recheck current eligibility and contact before delivery.
- [Exposure beyond the participants] → Bind content to explicit destinations, mark mail as untrusted data and withhold private calls from general event and hook projections.

## Operational surface

Use an isolated three-peer profile for a question, a crossed answer and one correction. Inspect actual requests and stored participant histories, withhold authority and replay the same turn. Existing built-in definitions and the storage protocol remain unchanged.
