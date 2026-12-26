# Design

## Context

A per-alias lock already covers admission, listing, call and shutdown. Acknowledged listing failures and ambiguous transport errors currently retire that worker identically. Private disk metadata is scoped to the exact authorized context.

## Goals / Non-Goals

Preserve the previous complete listing only within a confirmed session. Keep failure and stale disclosure local to an alias. Do not retry effects, change permission matching, introduce a second task manager or persist session identities. Unsolicited list change scheduling and new listing kinds follow separately.

## Decisions

Use a typed, body-free JSON-RPC rejection for a matching valid error envelope. Only a listing can keep its connection on this result. Fully received invalid pages or schemas never replace the complete catalog. Distinguish cancellation, I/O loss, malformed envelopes and contradictory HTTP session evidence before fallback.

Keep the bounded prior listing and its existing context digest in client state under the operation lock. Invalidate live retention before closing. Recheck route membership and session identity before fallback. Report a fixed diagnostic on a retained live projection. Never publish a partial page or refresh disk metadata on this path.

## Risks / Trade-offs

A previous listing uses memory until replacement or retirement. Keep it under the existing MCP bounds. A retained tool may still fail on a later invocation. Ordinary tool failure and cancellation rules apply with no automatic resubmission. Without an HTTP session ID, fail closed.

## Integration contract

The existing MCP stdio and Streamable HTTP clients produce live, stale or degraded alias status. Native child process fixtures and isolated HTTP endpoints must prove exact listing and call order. A verified prior session may serve a subsequent permitted call after refusing a listing. Session loss, changed credentials or broken proof must prevent it. Existing disabled-server, private cache, OAuth logout, cleanup and recovery fixtures must stay green.

## Operational surface

Kuru tools and the terminal retain the existing four status values. A live status may carry a fixed refresh warning or a cache diagnostic. Preserve the existing provider-visible stale metadata contract for authority-matched entries. If the process can safely show only prior tool names, omit them from all provider and hook offers. Keep at most one response limit of serialized metadata per alias beyond the current offer. No setting enables fallback across sessions.
