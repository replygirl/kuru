# Design

## Context

The request client's read timer includes time before response headers. A large multipart upload can still be sending when the timer fires. A temporary download ID, a forum topic, a room check and a resumable Discord sequence likewise have distinct lifetimes. Treating all of them as final on the first change loses valid work. The listing also acquires the same operation lock twice.

## Goals / Non-Goals

Keep slow progress and safe retries visible. Never replay an outbound effect, follow a redirect or dispatch an unverified direct message. Existing access, workspace and session rules stay in force.

## Decisions

- Supply known-length audio through bounded chunks. Use upload progress to renew the silence window, then bound waits for headers and body chunks. Keep the upload URL and credentials restricted to their original destination.
- Use Telegram's stable file identity for metadata and route only actual topic messages to a topic. Reject contradictory identity or incomplete replies.
- Retain private-room verification across temporary failures. Keep a single resumable sequence over reconnects, with delayed retries after consecutive failed attempts and cancellation on receiver shutdown. Distinguish invalidated sessions from invalid configuration.
- Load native roots on a blocking worker for secure socket connections. Build on the existing TLS implementation and keep loopback sessions restricted to fixtures.
- Check listing and delivery state under one operation lock. Preserve the access record for revocation if the delivery window is corrupt.

## Risks / Trade-offs

A send can be accepted without a confirmed response. Keep its result uncertain and do not resubmit. Repeated socket failures can leave an installation offline. Expose the problem without retaining an unbounded event queue.

## Operational surface

All supported binaries keep their existing native process and outbound connection limits. Telegram uses HTTPS. Discord and Slack use HTTPS and secure WebSockets. No public bind address or container is involved. Credentials stay with the selected local account. Synthetic peers listen only on the test runner's loopback address.

## Integration contract

Exercise local HTTP, multipart and WebSocket peers, including delays, changed Telegram identifiers and Discord failure sequences. Keep direct and group audiences separate. Diagnostic events and errors exclude credentials, message content and remote failure strings. No real bot or account is needed.
