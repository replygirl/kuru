## Context

The client already routes server requests on the active JSON-RPC exchange. Permission and workspace reviews can be delegated to other attachments. A person's direct answer carries different authority and belongs only to the origin of an active local prompt.

## Goals / Non-Goals

Implement forms and URL consent, bounded validation, cancellation and active progress accounting for MCP. Keep the question transport reusable without enabling model answers, permission changes, credential collection, push input, browser automation, sampling or the separate ask-user tool.

## Decisions

- Carry a bounded one-shot question and reply through the original local admission. No sender is present during remote submission, discovery or standalone notification reception. Select transport cancellation while waiting.
- Parse the [MCP form subset](https://modelcontextprotocol.io/specification/2025-11-25/client/elicitation) into displayable field types. Reject invalid declarations before display and validate the returned object. Avoid logging form data or automatically accepting defaults.
- Permit only checked web URLs, without credentials or hidden control characters. Require explicit consent after a complete view, then use the existing desktop opener. Do not fetch or inspect the site.
- Pause the call's progress clock only while a human can respond. Bound requests per call. Neither stale traffic nor automatic cancellations count as progress.

## Risks / Trade-offs

Small terminals and excessive fields can hide authority. Limit metadata and disable confirmation when the necessary display is incomplete. Fail conservatively on unsupported input. The remote tool can return data it already received, subject to the existing result boundary.

## Integration contract

Use [the negotiated revision](https://modelcontextprotocol.io/specification/2025-06-18/client/elicitation) for form and URL availability and the originating request ID, alias and route. Reject sampling and unrelated client requests. Preserve connection shutdown and uncertain effects on loss of the underlying exchange. Verify against isolated HTTP and native stdio peers using fake values.

## Operational surface

A local human sees the alias, message and editable form or a full web address with its host. Deliberate keys accept or decline. Escape dismisses. No approval or answer appears in replay or the ordinary transcript. The terminal resumes the pending call, preserving any draft.
