# Design

## Context

The runtime already holds one turn's tool counter, hook budget, provider semaphore, cancellation signal and checked owner. A worker can call native workspace tools. The originating part's offer and the worker's private writer remain available throughout that work. Further handoffs need to preserve these boundaries and the order of public results.

## Goals / Non-Goals

Support bounded worker children and useful overlap for independent sibling inferences while preserving the current part pool. Keep mode decisions declarative. Do not alter peer consultation, built-in destinations, model choice, storage shape, provider protocols, approval scopes or operating-system process authority.

## Decisions

- Use a closed `work.workers` statement with `depth` and `fan_out`. Runtime defaults are three levels and four direct workers. Limits cannot enable delegation. A free-form role selector would let authors assign standing supervisory authority.
- Keep one dispatch owner for all budget and side-effect decisions. Reserve eligible siblings in proposal order. Independent first requests can progress while earlier work awaits tools. Running each complete subtree on a separate task would allow completion timing to decide which writes get the last slot.
- Keep the provider permit around each exchange and the worker's writer until final settlement. A permit held while waiting on a child would deadlock with a pool of one.
- Pass only the admitted brief into a child's fresh input and link records by checked parent identity. Carrying an entire requester history would disclose unrelated work.

## Risks / Trade-offs

- [A waiting sibling holds a permit] → Bound each group by available provider capacity. Every completed request releases its permit before a tool or child wait.
- [A previous sibling activates a nested instruction] → Bind proposals to the instruction generation at inference and require replanning before stale effects.
- [A failure interrupts durable settlement] → Drain workers, preserve the existing uncertain-effect marker and report the original failure.

## Operational surface

No new deployment surface or user-wide setting. Existing modes retain their current destinations. The mode reader rejects unsupported limits before activation.

## Integration contract

Use the existing permit pool, native command owner, per-invocation accounting and project worker records. Retain the one-turn handoff share across levels, alongside the cap on every tool call. Public progress carries typed states and limit reasons.

## Interaction

Keep permission prompts attached to the initiating part and acting worker. A refusal or limit returns through the caller's existing tool result. Report a limited subtree in the turn's normal events, terminal status and structured headless output.

## Behavioral evaluation

An isolated mode and scripted provider reverse sibling completion, saturate a shared allowance and cancel a waiting provider during a live shell command. Verify one-permit completion, matching outcomes and no remaining command, duplicate usage, privilege escalation or cross-worker transcript entry.
