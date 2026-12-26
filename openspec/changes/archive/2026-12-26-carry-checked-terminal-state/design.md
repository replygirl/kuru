# Design

## Context

The CLI already validates routes and keeps each command's authority inside its existing preflight. Some branches reconstruct those facts through an assertion after a match or a queue check. UI event handlers sometimes check a pending operation twice.

## Goals / Non-Goals

Retain the command, signal, handle or selected row for precisely its current lifetime. Preserve approval, cancellation, output formats and shutdown. Keep the single existing command registry and terminal loop.

## Decisions

1. Destructure the matched input once and use the enclosing error path where a missing value could matter. Substituting an empty command could grant an unreviewed effect.
2. Keep idle receivers dormant. Polling closed channels on an empty slot would cause a busy loop.
3. Stop publication on missing handles. Reopening stage names would discard retained identity.

## Risks / Trade-offs

- [Risk] Returning early after launching work → Retain existing cleanup owners and drain paths, then check cancellation fixtures.
- [Risk] Changing paging or assignment order → Preserve the direction of both page updates and review completed terminal frames.

## Seam ownership

CLI admission owns routing and preflight. The headless observer owns only its event stream. The interactive loop keeps authority for attached requests and terminal restoration. Private staging owns temporary files until publication or checked cleanup.

## Integration contract

Keep native terminal entry and restoration, channel order, exit status and exported bytes stable. Preserve checked directory and file identity through private export publication. No new command syntax or persistent format is introduced.

## Operational surface

The installed binary continues to run in the user's terminal or existing noninteractive process. It opens no additional listener, asks for no new credentials and adds no process, network or architecture requirement. The same platform fixtures exercise the existing package.
