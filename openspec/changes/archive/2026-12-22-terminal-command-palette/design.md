# Design

## Context

Tab cycling currently snapshots a whole draft and only runs when idle. The composer already knows the runtime selections, approved registry, paste ranges and busy policy.

## Goals / Non-Goals

Keep navigation local and share editor safeguards. File suggestions and new command handlers remain separate changes.

## Decisions

- Query the effective registry and rank one list, sharing usage with help and the existing busy action with dispatch. A second palette catalog could advertise stale commands.
- Keep selection, explicit movement and the cycle together. Use the existing range editor with a byte-budget check. Replacing the full draft would lose paste metadata.
- Keep the live cursor in the composer. Draw a small window above it and yield to modal surfaces. A picker would take over typing.

## Risks / Trade-offs

- An inferred command may have durable effects. Explicit selection or a full name is required for those commands.
- Long lists could displace input. Cap their height and follow the selection, reserving room for the cursor.

## Operational surface

Local terminal input and completed frames only. All supported native terminals use the same handler. No secrets, services or new executables.
