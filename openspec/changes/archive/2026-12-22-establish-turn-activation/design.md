# Design

## Context

The runtime holds persistent modeled state in the project. Selection needs a narrower view of that state. The speaker also owns private history and tool continuations.

## Goals / Non-Goals

Make selection reproducible across resume and safe across parallel sessions. Profile-specific psychological tuning, shortlisting and new casts are separate changes.

## Decisions

- Start the request with empty current evidence. Include a report only after durable acceptance. Comparing values before and after a turn would lose repeated reports of the same number.
- Use completed session ordinals for fading. Wall time would make a replay depend on how long the user waited. Store optional numeric history in session state so failed or concurrent turns cannot publish a winning signal.
- Resolve direction in core before calling the facing policy and check eligibility again in the runtime. Initial targeted input still reaches only its intended recipient.
- Reevaluate on declared report boundaries. Starting the next actor with fresh context prevents a tool result or private message from crossing actor boundaries. Keep invocation accounting, cancellation and turn budgets in place.

## Risks / Trade-offs

A hook can stop a later dispatch after effects have already begun. Preserve their ordinary receipts and uncertainty handling. Older events lack numbers, so decoding must tolerate missing evidence without inventing a zero.

## Operational surface

The existing selection trace shows the chosen identity, reason and available numeric evidence. No raw report notes are added to that trace.

## Behavior delta

Earlier reports cannot win a silent turn. The original profiles use authored order on silence, preserve continuity on equal reported maxima and hold their speaker once chosen. Alternate profiles can change the decision or pass the voice without changing permission authority.
