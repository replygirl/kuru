# Design

## Context

The listener uses one checked driver at a time. Existing public turns retain the raw request, its ingress identity and any authoritative answer. The owner can page compact origin evidence and hydrate selected turns from one immutable cut.

## Goals / Non-Goals

Support truthful task lookup, listing, cancellation and immediate admission without blocking on the active turn. Leave synchronous direct sends compatible. Do not introduce a secondary durable task store, an event control API or a new credential.

## Decisions

- Derive each address from the project history, session and journal key. Require a matching binding, endpoint, stored message and ingress marker. A prefix or a matching human prompt cannot authorize a read.
- Retain just the live task's admission notification and cancellation token. A new task is visible after its journal checkpoint. A completed result wins a cancellation race. Lookup uses the checked memory reader independently of the running harness.
- Count matching evidence in key order under one cut. Keep only the requested newest window ordered by status timestamp and task ID, and hydrate selected history under that same cut. A mutable offset across requests could repeat tasks on a tie.
- The synchronous caller retains disconnect cancellation. Explicit immediate work keeps a service lifetime guard so closing HTTP intake cannot release a running turn or disable the second signal.

## Risks / Trade-offs

An exact count scans qualifying state and can cost more than point lookup. Bound pages, selected material and reply bytes. A retained unfinished journal with no proven active worker cannot prove that a provider did no work. Report that uncertainty without repeating it.

## Integration contract

Follow the [A2A 1.0 JSON-RPC and task definitions](https://a2a-protocol.org/v1.0.0/specification/) for request configuration, task status, history limits, filters, cursor fields and errors. Use the existing exact bearer, text and version checks. Parse and format status times with the workspace's pinned time release. Do not expose arbitrary runtime diagnostics, events or internal task-store keys.

## Operational surface

Existing synchronous calls continue to wait for a direct message. Requesting an immediate task allows later reads and cancellation. Calls stay on the original endpoint. First signal drains admitted work. Second signal requests cancellation. No new switch, migration or deployment step.
