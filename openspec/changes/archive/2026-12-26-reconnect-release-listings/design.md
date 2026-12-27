# Design

## Context

Every acceptance invocation reads the published release list afresh. An isolated connection timeout ends selection before any release can be inspected.

## Decisions

Retry the fixed page GET once only when reqwest reports both a connection error and a timeout. Keeping this in the listing code leaves status checks, asset transfers and installation attempts single-shot.

## Integration contract

Delivery constructs `GET https://api.github.com/repos/replygirl/kuru/releases?page=N` locally for each page. Reuse the exact URL and metadata headers. GitHub owns the release array and pagination header. Parse them once with the existing size, page and target checks. In tests a local DNS resolver returns a timed-out lookup before a real loopback response. It uses no credentials.

## Risks / Trade-offs

A persistent outage can consume one extra connection timeout per failed page. Selection still fails on an unreadable page and cannot report a missing predecessor from a partial list.
