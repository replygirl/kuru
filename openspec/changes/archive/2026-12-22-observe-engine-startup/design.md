# Design

## Context

The memory service already shares an `OpenTicks` counter with the server it
opens. During Dolt bootstrap, the supervisor sees the completed SQL steps
and the opener sees only the final Ready frame. A single instant also
bounds the opener's authenticated probe and its first branch pools.

## Goals / Non-Goals

Use the existing supervisor channel and open counter. Preserve startup
ownership and failure diagnostics, private channel isolation, template
adoption checks and reader-only attachment. Exclude service election,
post-open RPC and statement budgets and the separate shutdown audit.

## Decisions

- Opt into increasing counts on the private supervisor response stream.
  A second status file would require its own identity, lifetime, permission
  and cleanup rules. A periodic heartbeat would mask a blocked query.
- Relay completed authenticated work. A local watch can coalesce consecutive
  bootstrap completions and keep phase names inside the supervisor. A
  connection alone proves no progress while the selected port could still
  serve another directory.
- Carry a silence interval through the server's opening phase. An expiration
  instant inherited from an earlier successful phase would penalize every
  later pool. Keep statement ceilings for retained pools and the existing
  handling of a stalled first return.

## Risks / Trade-offs

- Slow or dead parent → bound private channel silence, observe channel loss
  and retain the old child and lease through cleanup.
- False port attribution → require the same authenticated directory and
  keep the existing proof and retry-count requirements.
- A compatibility override selects an older supervisor → legacy requests
  omit progress and receive the original terminal shape. A supervisor
  that cannot parse a new request fails closed.

## Operational surface

No change to binary packaging, network listener, data location or credentials.
Unix uses the owned input and output pipes. Windows uses the existing
authenticated private pipe. Only a startup request opting into progress
receives intermediate counts. User commands and open stage names stay the same.

## Integration contract

Connection attempts still authenticate the selected SQL instance and
directory before any bootstrap write. A completed step never bypasses the
final project and instance checks. Cleanup observes the actual child. Tests
use the bundled Dolt engine, private stores and controlled local channels.
