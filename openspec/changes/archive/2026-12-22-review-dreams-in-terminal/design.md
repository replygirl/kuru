# Design

## Context

The runtime already owns eligibility, publication, exact-ref rejection and recovery. Terminal inspection owns a bounded list, an independently scrollable detail, keyboard focus and a typed continuation handed to the existing worker.

## Goals / Non-Goals

Share that focus and dispatch path. Preserve the independent CLI recovery interface, provider behavior and on-disk reports. No approval queue or inferred success.

## Decisions

- Carry the selected typed record with the panel until explicit dispatch. Reconstructing a target from a branch string or row index could act on a newer revision.
- Use a function key for decisions, since pasted text may arrive as ordinary key and Enter events. A confirmation keeps the selection visible and discards navigation until cancelled or confirmed.
- Render only checked projections and typed outcomes. Reading the candidate inventory cannot prove whether a missing branch was accepted, discarded or replaced.
- Stage complete candidates by pausing the real runtime in native tests. Forged report rows would bypass validation and fail to exercise the publication protocol.

## Risks / Trade-offs

- Uncertain publication can prevent ordinary refresh. Give the original outcome check priority and keep unrelated writes out of this path.
- Opening each branch eagerly would multiply attachments. Read a bounded inventory, then inspect only the selected item.
- Long identities and proposals could hide the action labels. Keep controls separate from the scrollable detail and inspect narrow and wide terminal frames.

## Operational surface

The terminal reuses its local managed memory connection, authenticated runtime operations and standard native CI fixtures. The test-only Cargo feature exposes deterministic pause points to those fixtures. Ordinary builds gain no listener, protocol, service, credential, deployment step or new dependency.
