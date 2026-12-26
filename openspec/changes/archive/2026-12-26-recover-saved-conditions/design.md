# Design

## Context

A condition row follows a mode ID and its session or shared scope across declaration edits. A new signal or frame update can retain an older invalid entry. The policy revision fixture previously sampled only pacing.

## Decisions

Check the record's closed structure and revision before accepting reset. Recover from a declaration mismatch by replacing supplied signals and the frame with empty overrides in the same checked write as a normal update. Never silently discard overrides on a read. Keep the one-based signal marker monotonic and preserve a held level if there is no current release event. Include actual quantity estimates and zone restrictions in the compiled behavior fixture.

## Operational surface

Only the local idle `/condition` command acts on the reviewed mode and project. The existing private memory service and conditional state publication handle the write. This adds no service, network listener, secret, provider request, release dependency or architecture requirement.

## Risks / Trade-offs

In shared scope reset affects future turns in other sessions. Report that scope and keep admitted snapshots stable. Refuse unfamiliar or ambiguous records so older code cannot discard newer data. A refreshed revision pin changes current mode digests while earlier records keep their original provenance.
