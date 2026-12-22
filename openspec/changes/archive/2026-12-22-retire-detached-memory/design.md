# Design

## Context

The service joins each transport handler. A handler retains ownership during accepted work, including a request from a client that disappears. The store also drains writes during close.

## Goals / Non-Goals

Keep the existing shutdown, startup and recovery machinery. No separate counter, background scheduler or provider access.

## Decisions

- Use the existing empty attachment set and authenticated starter state. A separate work counter would duplicate handler lifetime and risk diverging after cancellation.
- Keep the pre-handoff deadline relative to endpoint publication. Closing on every empty set would drop the owner before its starter arrives.

## Risks / Trade-offs

A later standalone command may start a fresh engine. Exercise overlapping commands and a clean restart against the same project.

## Operational surface

The service keeps its existing checked transport and releases ownership only after engine reap. Completed clients observe the same command results.

## Integration contract

Preserve the bounded configuration parser and accept the legacy trailing launch argument. The owner loop never consults either value. Rejecting the key would make existing profiles unusable.
