# Design

## Context

The checked image retains both sizes. The runner moves the attachment into the chosen session and has no size information by the time it formats a reply.

## Decisions

Read the two sizes before admission. Use the ordinary reply for a one-line reduction notice after a successful new turn. Leave the caption, model request, speech reading, approval checks and stored answer untouched.

## Integration contract

The runner owns the public reply. Telegram, Discord and Slack keep their existing delivery identifiers, thread addressing and packet rules. A synthetic Telegram photo and a local subscription endpoint exercise the common path.

## Operational surface

All verification uses existing loopback clients and temporary project state. No new listener, credentials or service registration.

## Risks / Trade-offs

An unsupported model cannot accept an image. A replay may return a stored answer. Both retain their current messages without a new size notice.
