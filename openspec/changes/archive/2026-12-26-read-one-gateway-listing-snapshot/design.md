# Design

## Context

Listing released the operation lock after reading access data and took it again for delivery history. A busy second acquisition could produce an incorrect warning. A credential rotation test also used the real service namespace for a synthetic record.

## Goals / Non-Goals

Keep access status and delivery status consistent. Do not change the delivery window, pairing policy or production credential namespace.

## Decisions

Read the access book and validate the window in one operation. Return busy errors from acquiring the lock. Only report unavailable evidence after actually checking the file. Keep the rotation exercise behind its existing opt-in and route test installation, inspection and removal to the dedicated synthetic service.

## Risks / Trade-offs

Decode a bounded window while the existing lock is held, then format the report after releasing it. Check lock contention, a missing or corrupt window and the ordinary listing with isolated files. No developer credentials are necessary.
