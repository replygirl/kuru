# Design

## Context

The gateway worker keeps retrying the original Discord session while the foreground receiver has already suspended due plans. Filtering every non-message dispatch loses the end of replay. A quiet account can then stay suspended indefinitely.

## Decisions

Queue an outage behind earlier deliveries. Its watch channel lets the socket confirm recovery without consuming a message slot or interrupting heartbeats when the queue is full. The receiver processes pending room checks and earlier messages before reporting recovery. The scheduler then checks due plans once through the usual reservation and delivery path. The public message-only API skips this progress indication.

## Integration contract

Kuru owns the Discord Gateway v10 socket, verified session and sequence. Only an advancing `RESUMED` dispatch on a checked resume path can end an announced outage. The loopback fixtures use synthetic accounts, a temporary project and the existing packet shapes. Account and message identities, stored plans, reply nonces and Telegram confirmation offsets stay unchanged.

## Operational surface

The existing foreground gateway owns the inbox. Local checks bind loopback only, with no live bot, scheduler installation or user account. There are no changes to credential sources or network endpoints.

## Risks / Trade-offs

An addressed replay or a held room check may precede recovery. A full queue must preserve its messages and the end of replay. A duplicate dispatch must never cause another charged attempt. Telegram still requires its empty page and Slack starts a fresh connection on socket loss.
