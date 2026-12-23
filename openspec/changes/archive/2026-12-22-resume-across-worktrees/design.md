# Design

## Context

The selected project and the session's tool root can differ. Session
admission and provider preparation already have a boundary where failures can
release a claim before actor work.

## Goals / Non-Goals

Keep the catalog and underlying project fixed during the switch. A missing
workspace remains inspectable and forkable. No automatic remapping of files,
unattended approvals or changes to the network protocol.

## Decisions

- Resolve after the opened directory's reviewed memory setup. A separate
  speculative inspection would start an extra engine and could bypass local
  memory configuration.
- Join the live generation by its existing handoff path. A new election could
  silently acquire a replacement store or drop the original terminal.
- Rebuild workspace authority and tools using the same launch code as a fresh
  invocation. Mutating a running provider and tool host in place risks keeping
  stale file roots or commands.
- Keep the old driver until the target is ready. Stop its workers without
  triggering an exit dream. Suspend native terminal input during target
  review and recreate display subscriptions on success.

## Integration contract

Bind the target by project scope, physical store instance, service generation,
retained Git and directory identities, and an exact catalog row. Refuse changed
evidence before provider activation. Keep account destination checks and
session-only grant reset. A rejected switch must close its own admission
and preserve the current one.

## Operational surface

Run in the existing CLI or terminal and the project's current private memory
service. No new listener, connection limit, credentials, container or binary.
Exercise the desktop targets with isolated state and local providers.

## Risks / Trade-offs

- [Changed link or superseded session] → Verify again around review,
  admission and construction.
- [Dropped input or terminal control] → Settle the selection job, retain
  composer text and use the existing terminal suspension and cleanup paths.
- [Unavailable checkout] → Keep the current driver and identify export and
  fork as recovery choices.
