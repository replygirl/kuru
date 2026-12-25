# Design

## Context

`Rpc` keeps the sender of an unbounded tokio channel and waits on a oneshot carried inside the queued `Close`. In tokio 1.53.2 a send first reserves its slot and then pushes the message. Dropping the receiver closes the channel and drains the messages already pushed, once. A send caught between those steps succeeds, but its message stays in the channel until every sender is dropped. The waiting `Rpc` is that sender.

The failed-request path exposes this. The worker sends its reply, which wakes the caller, and only then returns and drops its receiver. By that point the phase is `Confirmed`, so the caller's other wait, for `Retained`, cannot end either. Before `observe-protocol-progress` a fixed timeout hid the stranded close by returning the recorded completion.

## Goals / Non-Goals

**Goals:** every accepted command is released before the worker exits, on every exit path.

**Non-Goals:** new timeouts, a different channel, or changes to cleanup and hold ownership.

## Decisions

After the worker returns, close the channel and receive until it ends. A closed tokio channel reports its end only when no accepted send is still in flight. The remaining wait is the sender's own push, not a time limit. Each released command drops its hold before its reply sender, as the existing `Close` field order requires.

Closing the channel before the failure reply would cover this caller only. A cancelled request can also queue its close while the worker is exiting.

Restoring a timeout was rejected. It would delay a confirmed result and could report a wrong one.

## Risks / Trade-offs

A sender stopped between reserving and pushing would hold the worker's thread. The worker has already settled its child process by then, so only that idle thread waits.
