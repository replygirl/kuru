# Design

## Context

The application captures output from two selected mise commands. Waiting on the entire future conflates compilation with a hung process. Prefix retention ends long before a busy build can finish. The advisory HTTP client similarly times an entire body.

## Goals / Non-Goals

Respond to completion immediately and distinguish idle work from elapsed time. Keep build tooling deadlines and the separate verified Windows publication handoff outside this change.

## Decisions

Renew on successful reads including the unretained suffix and on one-way transitions such as EOF. Observe real native cleanup advancement. Polling, empty readiness and the passage of time grant no progress. Continue to require successful exit and checked artifact identity. Use the HTTP client's read inactivity support so slow chunks can finish under the existing response cap.

## Operational surface

Source updates use the user's selected local checkout and native target. No new listeners, services, binaries, credentials or packaging steps. A failed build cannot reach publication. Ownership stays with the process group or Windows job through cleanup.

## Integration contract

Use the existing release manifest route, origin rules, redirect limits, error classification and bounded response size. Loopback tests exercise the same client with synthetic responses and no credentials.

## Risks / Trade-offs

Noisy commands can keep the idle clock renewed. Keep bounded capture, cancellation priority and explicit source selection. Only the user-facing build opts into progress tracking on the shared Windows command path.
