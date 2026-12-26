# Design

## Context

A Telegram [getUpdates request](https://core.telegram.org/bots/api#getupdates) confirms pending entries below its offset immediately. The existing connection verifies each page of up to eight entries. A receiver may need to answer a later request before it can complete the first one.

## Goals / Non-Goals

Keep the acknowledgement rule in the transport. The inbox does not choose a recipient, open a project or decide whether a turn succeeded. The stored delivery window and session journal still own reconciliation.

## Decisions

- Retain a single page, a small ordered list of already observed offsets and at most one later unsettled entry. An unbounded backlog would let an unreachable reviewer occupy memory indefinitely.
- Poll the unconfirmed prefix while waiting, verify the exact repeated sequence and expose only fresh entries. Advancing on receipt would silently discard work on a crash. Holding all intake until completion would prevent the requested answer.
- Require explicit settlement. When the page fills, tell the caller to finish or refuse the pending request. When a repeated prefix changes, drop the offset and resynchronize after finishing the active work.
- Keep offsets in memory only. Start at zero, reset after an empty page and discard offsets after a day or a clock reversal. A stored high offset can erase updates when Telegram [restarts the numbering after inactivity](https://core.telegram.org/bots/api#update).

## Risks / Trade-offs

- Repeating an unchanged prefix can return immediately → expose an idle result so the service can pace polls.
- An operator stops during a request → restart from zero and let the delivery window and journal settle any retry.
- A malformed message shares a valid sequence → require its own settlement, preserving later valid entries.

## Integration contract

Only the existing Telegram connection chooses the origin, verifies responses and reports issues. Keep tokens and raw payloads out of failure paths and use only a synthetic loopback bot for local tests.
