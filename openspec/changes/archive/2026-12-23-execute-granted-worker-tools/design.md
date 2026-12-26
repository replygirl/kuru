# Design

## Context

A checked worker has its own provider identity, bounded turn request stream and private writer. The existing turn dispatcher already settles file mutations, observes newly admitted instructions and passes retained process authority to the tool host. The session job table enforces a shared capacity.

## Goals / Non-Goals

Use the same host boundary and checked offer for all workspace actions. Keep the initiating actor's identity for authorization and every session checkpoint. Restrict workers to a small positive list of native operations. This change adds no new command transport, permission type, memory namespace or provider-specific route.

## Decisions

- Capture eligible native specs with the existing worker offer. A fresh discovery could reveal capabilities the part never had. Withhold user questions and conversational tools, images, hosted search and remote protocols.
- Extract the native dispatch path and share it with workers. A second launcher would duplicate mutation settlement, cancellation and instruction invalidation. Charge proposals and run hooks on the original turn. Bound receipts in the worker's request window and private transcript, with no recovery handle that could leak to a part.
- Keep the same grant scope. Decorate the foreground approval display with the initiating part and worker number. A dedicated worker principal would lose existing file grants.
- Add the checked worker ID as an optional job owner in the same table. A separate table per worker would multiply process capacity. Keep the actual session ID intact and release just that owner's jobs on every completion path.

## Risks / Trade-offs

- A new instruction can invalidate pending proposals from the caller. Carry the same generation across worker dispatch and require fresh planning.
- A command can outlive an interrupted request. Retain its native barrier and drain the worker's jobs before publishing completion.
- Transcript sizes depend on tool outputs. Make whole-step bounds explicit and stop before dispatching work whose receipt cannot be retained.

## Operational surface

No service listener, migration or new deployment path. The existing terminal and headless command continue to expose progress and typed refusals.

## Integration contract

Use the same tool host, grant service, review sender and real native job lifecycle as the initiating part. Preserve checked file roots and shell authority, with no operating-system isolation claim.

## Interaction

Show the part and worker ordinal above the exact scope of each permission ask. In unattended use keep the refusal typed and leave the target untouched.

## Behavioral evaluation

Adversarial scripted workers request unoffered operations, cross a protected target through a hook and use a shared allowance at capacity. Real files, a live child and an isolated terminal provide independent observations.
