# Design

## Context

The memory facade exposes a bounded sorted inventory, typed scope statuses, and a checked exact-scope import that already owns maintenance through close. The ordinary configuration snapshot also discovers project instructions and tools.

## Goals / Non-Goals

Preserve the inventory's limits, source and activation guarantees while making interruptions and partial outcomes visible. Leave automatic import, storage format, recovery and explicit remapping unchanged.

## Decisions

- Select user and managed configuration in the existing snapshot parser with workspace discovery disabled. This keeps constraints and validation consistent without traversing projects or granting the current directory authority over others.
- Use one complete inventory and serially admit each eligible scope. Independent maintenance permits isolate failures and bound live engine work. Parallel import would compete for provisioning, disk and process resources.
- Retain the data-directory identity and recheck before each admission. Await the current owned operation on interrupt, start no more and include outstanding scopes in the JSON report. Reconcile through a fresh inventory on rerun. A new batch journal would duplicate existing activation evidence.

## Risks / Trade-offs

Repeated snapshots cost more than copying one shared image but preserve per-project receipts. A busy or changed target may refuse after inventory. Preserve typed refusals and report unknown outcomes without printing private error content or assuming rollback.

## Operational surface

The installed executable reads the chosen Kuru data directory and local configuration. Only one project is admitted at a time. The embedded engine stays on its existing private loopback connection. No external service or provider credential is needed on any supported target. The command emits one JSON report and exits unsuccessfully on interruption or unresolved work.

## Integration contract

The inventory validates opaque project scopes and committed rows in the original SQLite database and WAL. Pass each eligible scope unchanged to the existing exact-scope import. The validated Dolt activation receipt supplies the resulting counts, snapshot digest and revision. Unattributed rows appear only as a count.
