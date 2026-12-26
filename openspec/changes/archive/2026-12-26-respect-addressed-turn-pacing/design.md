## Context

The person can address a single peer. Participation already distinguishes
that explicit choice from a shortlist decision. Pacing had treated all
other peers as withheld, adding declared buildup on every direct turn
and potentially forcing a hold.

## Decisions

Use the existing participation decision. A peer outside a direct request
still takes the normal single tick, including recovery toward its baseline
when idle. Only a mode withholding a contribution may add buildup.
Preserve the declared hold and release semantics and the saved turn.
Record the idle transition in the condition behavior revision.

## Risks / Trade-offs

Check both the initially idle and already active peer. Keep undirected
selection, shared signals and replay independent. No new mode fields,
protocol changes or migrations are needed.
