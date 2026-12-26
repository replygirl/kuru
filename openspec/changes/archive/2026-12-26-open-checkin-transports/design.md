# Design

## Context

The normal receiver authenticates Telegram with getMe, Discord with a READY event and Slack with auth.test. A scheduled single send needs the same account identity but should avoid consuming an event socket's first messages.

## Goals / Non-Goals

Make the existing send operation usable by a short-lived process. Keep pairing, timing and permission decisions with their existing owners. No new credential, user scope or bot permission.

## Decisions

- Use the current user endpoint for Discord and the existing identity endpoints elsewhere. Booting Socket Mode or Discord Gateway would start or consume an event stream during setup.
- Query Telegram from offset zero with zero long-poll timeout. Pagination by higher offset would acknowledge earlier instructions that must remain available to the person.
- Distinguish unavailable replay on the two socket services. Reading older channel conversations would expand access beyond explicitly addressed events.
- Project only off candidates and prove their identity again in the application. Sending every pending message through a model turn would change ordinary delivery.

## Integration contract

The caller checks that the authenticated installation matches the saved conversation and owns the exclusive receiver lease. It applies queued off candidates using the active pairing before deciding to send. An incomplete queue must block delivery. Active services retain their existing inboxes.

## Risks / Trade-offs

- [An unprocessed page hides a later stop] → Surface incomplete status and never advance a positive offset to learn more.
- [A synthetic endpoint reaches a real service] → Use the existing loopback-only fixture validation.
- [A server replies with an invalid identity] → Use the same strict bot account validators as live receivers.
