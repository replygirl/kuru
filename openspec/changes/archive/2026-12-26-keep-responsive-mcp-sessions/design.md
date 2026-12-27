# Design

## Context

The request parser already distinguishes a complete JSON-RPC error from an invalid reply. Both the connection and route guards must recognize that distinction. A rejected HTTP DELETE likewise needs a terminal outcome or discovery keeps trying the same forbidden request.

## Decisions

Keep the existing validation, redaction and effect tracking. Preserve the connection only for a typed, matched reply. Retire a local HTTP handle on permanent rejection and still report the cleanup failure. Retry cleanup for uncertain network and server failures.

## Integration contract

The configured peer owns the endpoint and session. Fixtures speak the existing stdio and HTTP protocols, echo the request ID with its original type and record tool arguments and session headers. Keep expiry and malformed envelope handling distinct. A refused DELETE carries only its status into diagnostics.

## Risks / Trade-offs

A valid error can follow a side effect. Keep the effect uncertain, and never retry the tool automatically. A peer can keep a forbidden remote session alive after local retirement. Surface that rejection to the immediate caller.
