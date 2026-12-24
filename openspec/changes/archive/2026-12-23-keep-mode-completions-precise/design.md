# Design

## Context

Palette matching includes description prefixes. “Modeled” caused /parts to join the results for /model. A separate per-part model edit made the usage assertion stale.

## Goals / Non-Goals

Keep the short /mode and /model choice useful. Preserve the existing search behavior for other descriptions.

## Decisions

Describe the states as belonging to the parts. Exercise the complete current model syntax and retain the exact result counts. Verify against completed native frames.

## Risks / Trade-offs

A less precise search test could hide unrelated suggestions. Retain the narrowing, selection, editing and zero-dispatch assertions.

## Operational surface

The same local terminal executable uses the existing command catalog on all platforms. No additional permissions, secrets, endpoints, dependencies or connection limits are involved.
