# Design

## Context

The SQLx close future stops admission on creation. Dolt's pinned executable runs in a retained private probe or under a separate supervisor. The supervisor controls the engine and its lease. Once its lifetime closes, the parent can observe only the retained supervisor's exit.

## Goals / Non-Goals

Handle advancing probes, pool drains and native cleanup within these existing boundaries. Keep byte limits, exact session checks, startup authentication, collision retry policy, direct observer ownership and terminal errors.

## Decisions

- Record the last monotonic advance of the exact probe or cleanup phase. Resetting a timer per polling iteration could keep a wedged process alive. Forward probe advances to its own open, never include output in that channel.
- Construct all drain futures before polling. Sample each pool's remaining connections only while its close is pending. A shared deadline could interrupt a progressing sibling or let one sibling hide another's stall.
- Require observed process exit and completed log readers. A timer alone provides neither. Keep the existing checked owner fallback and final drain. Only the original reaper can finish after a failed wait.

## Integration contract

SQLx supplies the closed admission flag, remaining count and terminal close future. Native ownership supplies the child's actual status and, on Windows, retained Job observations. Probe stdout must still identify full pinned Dolt. A partial diagnostic cannot justify a port retry.

## Risks / Trade-offs

- [Slow observation] → sample pending pool counts with a short fraction of the existing silence interval and complete immediately on close.
- [Confused ownership] → maintain independent timers for each phase. Log output cannot defer process termination and a smaller pool cannot authorize a branch operation.
