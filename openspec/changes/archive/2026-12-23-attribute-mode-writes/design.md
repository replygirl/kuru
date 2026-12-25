# Design

## Context

Session admission owns one checked writable view. Actor work already receives a restricted projection through its grant. Delayed work and candidate operations can outlive the initiating future.

## Goals / Non-Goals

Use the per-mutation carrier from the dependencies. Preserve checked grants and the existing recovery paths. Leave historical wording lookup and roster adoption to the following changes.

## Decisions

1. Resolve the two version digests at session or mode selection, then clone bounded metadata for turn and actor views. Recomputing profile digests per write would repeat policy work.
2. Keep an admitted turn on a scoped immutable memory view. Clean it up on return or drop and reuse the original turn for interruption settlement. A process or task default could reach a sibling or miss a worker.
3. Compute each instruction digest from the exact selected actor identity. Carry a proposal's writer into its later actor-authored tool operations. Rebuilding a relationship instruction after a focus change could assign the wrong digest.
4. Keep generated inputs, markers and runtime control updates distinct from the actor contributions. Label checks apply before the presence check for writers, keeping a future caller from adding a second line to an unannotated operation.
5. Keep the hook, tool and receipt future on the heap for a dispatched batch. An ordinary note revision exceeded the default test stack when that future and its writer were part of every phase. This single allocation applies only to proposed batches.

## Risks / Trade-offs

- [Attribution changes private visibility] → Reuse the existing grant and the selected view. Keep serialized writer metadata out of prompts and operator events.
- [Deferred publication binds a different session] → Change the selected view only at the existing checked publication point and test transitions and interruption.
- [Runtime noise in history] → Reuse the existing commit without making a second write or causally unrelated read.

## Operational surface

No new commands, settings, services, accounts or dependencies. Previously unrecorded revisions stay unrecorded. Recovery and backup use the checked private service.
