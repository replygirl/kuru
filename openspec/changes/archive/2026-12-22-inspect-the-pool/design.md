# Design

## Context

The checked projection already distinguishes active and archived identities, evidence of publication and missing records. The terminal has an asynchronous command worker, keyboard ownership and a document overlay used for notes.

## Goals / Non-Goals

Preserve command, queue, permission and draft behavior without writing memory or waiting for a model. Keep routing, policy and storage out of rendering.

## Decisions

- Read through the existing command worker and transfer the checked continuation only when someone requests an older page. Direct reads in the draw loop could block the terminal and reorder results.
- Give the panel priority over the composer. Preserve its document and edit history in place. Routing key presses through a synthetic prompt would pollute recall.
- Use a scrollable selected detail and a compact list on small screens. The existing transcript renderer admits Markdown and durable conversation entries, both inappropriate for these private inspection values.

## Risks / Trade-offs

- A busy roster can hide a new permission prompt. Yield to the higher priority prompt and leave cancellation available.
- A paging failure can resemble empty history. Show explicit unavailability and keep a way back.
- Rendering arbitrary details could execute control sequences. Use the terminal's safe text rendering for every retained field.

## Operational surface

The existing native terminal and authenticated local memory connection handle these screens. Inspection adds no listener, external service, credential, engine version, architecture or deployment setting. One checked read attachment can follow an activity page until its continuation is exhausted or dropped. Exercise real PTYs and the supported Windows console on their existing native runners.
