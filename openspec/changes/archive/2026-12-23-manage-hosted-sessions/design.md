# Design

## Context

The control host and its private endpoint belong to exactly one admitted session. Session selection already lives in Harness and checks memory ownership, workspace binding, catalog generation and pending effects.

## Goals / Non-Goals

Give the original surface access to the existing local operations while preserving a single driver. No implicit cross-workspace trust, new network service, storage path or change to the terminal interaction model.

## Decisions

Submit a typed management request through the driver's idle boundary. Reject concurrent turns or another management operation. A grant to submit prompts never grants control of the project catalog. Return only the bounded projected catalog rows and their revision cursor to the original surface.

Changing the selected session or closing the host requires that the original client be alone. Reject late attaches while selection is pending. Complete accepted lifecycle work even after disconnection. Following a switch, retire the old endpoint, create a new public projection and publish a new authenticated endpoint before releasing the reply. A failure after a changed selection stops the old host instead of exposing the new conversation through the old record.

## Risks / Trade-offs

The original surface must detach its other observers before changing conversations. This keeps an observer from following it into an unshared session. A lost response can leave a committed catalog mutation. List saved sessions before retrying it.

## Interaction

The same original connection stays open across a successful change. It receives its new client ID, session ID and a fresh snapshot. A stale session, busy host or other live surface leaves the original selection accessible. Closing releases the current driver after normal cleanup, with no removal of saved history.

## Integration contract

Use the current version 1 JSON-RPC request framing. Reject unknown parameters and requests from an attached surface. Never return private session objects, raw storage errors, configuration paths, workspace secrets or private histories. Never forward a previous connection's unfinished submissions or permission grants across a switch.

## Operational surface

The local host retains the same version 1 stdio framing and owner-private
Unix socket or Windows named pipe. It uses the existing client limit of
16 and 512 KiB line limit. Selection rotates the endpoint record and its
secrets in the same process. There is no network listener, new platform
binary, external secret, deployment or separate service to configure.
