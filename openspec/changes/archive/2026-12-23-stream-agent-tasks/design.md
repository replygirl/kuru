# Design

## Context

The server already owns one active worker and a checked read-only view of task state. The selected speaker's progress channel also holds private material, and a turn ID alone can recur in another conversation.

## Goals / Non-Goals

Keep per-worker and subscriber storage independent of turn length. Preserve existing journal and progress types. The proposal defines the public scope.

## Decisions

Use the turn guard to fence a private producer for one worker. Read only that worker's new selected-speaker progress during dispatch. Keep a replaceable snapshot of public text and its truncation bit. Deduplicate unchanged text even when private progress was updated. Subscriptions hold a receiver for this worker only. No subscriber reads the harness channel, takes its turn guard or retains an open database snapshot.

Start the stream with the task from a checked cut. New sends use existing durable admission. Resubscriptions prove the same endpoint, retained conversation, turn and active worker identity before attaching. A terminal first task closes immediately. Otherwise a fresh checked task read after settlement supplies the last status and public answer. Missing proof closes with an evidence error. Disconnecting a watcher drops only its projection. The listener's existing worker guard and signal paths own all cleanup.

## Integration contract

Follow the [A2A 1.0 JSON-RPC binding](https://a2a-protocol.org/v1.0.0/specification/). SendStreamingMessage uses SendMessage parameters. SubscribeToTask requires a task ID. Both require the endpoint's bearer. Each SSE data event carries one JSON-RPC envelope with the caller's ID. Begin with a task, then use statusUpdate. Reject unknown tasks with -32001 and terminal subscriptions with -32004. Keep the existing request and reply byte budgets.

## Operational surface

The root and per-part cards report streaming. Clients retain a task ID for recovery, replace provisional text, and rely on settled output. Blank or transport-only keepalives have no task meaning. Push notifications, extended cards and client control remain unavailable. The listener retains its current two-stage shutdown contract.

## Risks / Trade-offs

Forwarding the full event channel would expose private state. Durable preview logs would duplicate evidence and add writes per token. A single replaceable snapshot per worker preserves bounded memory and operation cost.
