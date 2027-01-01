# Design

## Context

The tool host already holds full arguments, checked paths and a current shell
selection across its permission wait. Its foreground channel is also used for
direct human actions. An approval preview can omit or redact arguments.

## Goals / Non-Goals

Keep automatic review optional at the caller boundary and preserve all
pre-dispatch checks. This layer owns no transport, user preference storage,
model weights or agent history.

## Decisions

- Carry the review invitation on a turn's approval sender. A process-wide
  handler could unintentionally answer a guest, direct command or remote turn.
- Keep rule provenance at the matching boundary. Inferring authority from
  a displayed string or a list of tool names loses inherited asks.
- Use one bounded decision procedure with typed uncertainty and a settings
  watch. A global lock around inference would prevent prompt mode changes.
- Return the ordinary one-call outcome. A new persistent approval record
  would risk authorizing later effects.

## Risks / Trade-offs

- A classifier can mistake intent. Fall back on incomplete evidence and
  reserve risky operations and explicit asks for human review.
- Displaying or logging model-generated explanations can disclose data.
  Store only a bounded history of typed, content-free observations.
- An approved shell still runs under the selected profile. Reviewing an
  unrestricted shell requires separate user consent.
