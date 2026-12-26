## Context

A unit receipt verified by a replacement owner retires the former session. Its
uncertainty flag continues to fence all old views. Closing personal memory
retries reconciliation and currently treats that fence as a new pending write.
Opening personal memory also happens before the turn checks cancellation.

## Decisions

Let the personal cleanup path recognize a retired, checked successor after
the unit receipt is resolved. Close the old attachment and use the ordinary
checked selection for the next turn. Leave the obsolete session fenced.
Observe cancellation around admission only, without turning a cancelled open
into an unavailable store. Finish any earlier reconciliation first.

## Risks / Trade-offs

An ordinary closed or disconnected session has no recovery proof. Keep
pending or ambiguous writes attached and require their own outcome. Exercise
real owner replacement and subsequent admission. Update the original private
protocol evidence against the merged diff.
