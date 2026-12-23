# Design

## Context

The project resolver reads multiple checked components in the workspace
and the common Git administrative directory. The newly integrated async
audit also covers the retained workspace root and configuration reads.

## Goals / Non-Goals

Keep the coordinator responsive during admission and selection. Preserve
the existing trust checks, lifecycle locks and explicit separate-store
inspection paths. No new background service, cache or timer.

## Decisions

Use awaited workers for a complete read and its associated identity
checks. Pass retained directory and project handles so revalidation still
applies to the original observation. Keep purely synchronous callers on
the same checked implementation.

## Integration contract

A checked resolution may cross a scheduling boundary. Revalidate around
review and before admission, keeping the current driver until the exact
replacement is ready. The private service and destination account remain
bound to the selected physical store. Do not detach writes, child
launches or cleanup into unobserved work.

## Operational surface

The existing CLI, native terminal and private project service exercise
the same paths. No changes to deployment, environment or credentials.

## Risks / Trade-offs

A new scheduling gap could admit stale metadata. Exercise changed records
and denied targets, including the old driver after a failed transfer.
Avoid repeated lookups where a freshly validated identity is available.
