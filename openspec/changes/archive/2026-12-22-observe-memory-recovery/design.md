# Design

## Context

The timing inventory in `2026-12-22-observe-memory-waits` identifies the
SQLite inventory and exact selection reads and the CLI recovery loop.
A read pins source files and opens one SQLite transaction. A checked owner
outcome already waits for the registered request's settlement and guards
its read with the original generation and exact ref, base and head.

## Goals / Non-Goals

Keep the existing read-only source boundary, all cardinality bounds, the
exact match query and the owner mutation fence. Scope selection, automatic
first-open import, snapshot backup and RPC budgets stay separate.

## Decisions

- Share one progress observation across SQLite VM instructions, returned
  rows and terminal checks. A row-only check misses integrity work and a long
  search before the first matching row. A timer thread would duplicate the
  existing SQLite interruption mechanism and complicate connection teardown.
- Require ordinary source tables inside the pinned read transaction before
  scanning either one. An unrelated view can evaluate indefinitely while
  continuing to execute VM instructions.
- Use the checked query as the command's single outcome source. Polling
  uncertainty in the CLI delays the operator's diagnosis and cannot turn a
  missing request identity into proof.

## Risks / Trade-offs

- SQLite can block inside a native operation. Keep the separate lock-contention
  timeout and refuse a gap at the next observation, including completion.
- An inconclusive owner response can become provable later. Return promptly
  with the original failure and evidence so the operator can inspect the
  exact ref without an automatic retry.

## Operational surface

Existing `memory inventory`, `memory import` and `memory candidate-abandon`
commands retain their arguments and JSON success shapes on every target.
The inventory stall keeps the existing `deadline` refusal code. Explicit
abandonment failure retains the original diagnostic and selected outcome.
There are no changes to process topology, credentials or transport limits.

## Integration contract

Use the pinned rusqlite read-only connection with source and sidecar pins.
The supported SQLite source has Kuru application id, version 1 and ordinary
`messages` and `state` tables with the legacy columns. SQLite may rebuild SHM.
The managed owner alone observes the exact pending reference. Its typed
abandonment result and connection safeguards are unchanged.
