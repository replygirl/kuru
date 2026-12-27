# Design

## Context

A single timeout surrounds a whole control write and the initial read of a JSON line. A reader can drain a large snapshot continuously and still be disconnected. The standard output bridge already reports accepted byte counts for MCP, but control clients request no progress reports.

## Decisions

Use the bridge's accepted-byte reports for control as well. Keep final flush acknowledgement mandatory. Make native input progress observable during setup. On private streams wait for new bytes while receiving a bounded setup line and for each successful write or flush. Leave ordinary idle client reads alone. Retain partial input across competing events and keep the frame and client limits.

## Risks / Trade-offs

A peer making very slow progress may stay attached longer. Bound retained bytes and the number of clients independently. A closed pipe or a missed final acknowledgement must still fail and cannot trigger replay.

## Integration contract

The local control protocol and host still own authorization, loss and detachment semantics. Tests use the existing standard stream channels and a bounded duplex stream. Only successful byte transfers reset the ten-second silence window. No socket address, client message or version changes.
