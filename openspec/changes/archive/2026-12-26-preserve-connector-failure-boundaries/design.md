# Design

## Context

Typed provider and tool requests are already checked at their boundaries. Some downstream paths unwrap a second representation, assume that an incomplete update was impossible or panic on an unexpected permission outcome.

## Goals / Non-Goals

Preserve every valid request and effect verbatim. Keep error paths private and useful. This change adds no fallback credentials, approval bypasses, shell policies or speculative retries.

## Decisions

Carry the original validated value into each effect. A default value would silently change the target, and re-reading would introduce a race. In permission routing keep the explicit refusal channel so that unknown outcomes cannot turn into grants.

Retain proof of unfinished work in the owner responsible for settlement. For infallible stream sinks prefer taking the entire sink by value when finishing, since swallowing a failed write risks a partial redaction.

Stage the work by request admission, file and shell projection, then verification against existing contract fixtures. No stored-data migration is required.

## Risks / Trade-offs

- [Risk] New errors disclose request data → use fixed source-specific context with the same redaction as the surrounding error path.
- [Risk] A missing private transition masks an already-issued effect → preserve the existing receipt, cleanup and uncertainty machinery.

## Seam ownership

The credential manager owns binding and refresh. The permission and hook hosts own admission. Verified file edits own publication and shell observers own their redacted, bounded captures. Runtime continues to own every model turn.

## Integration contract

Provider, MCP, shell and file tool request and reply shapes remain unchanged. Keep the same retry, destination, timeout, account and decode rules. Use isolated fixture identities exclusively.
