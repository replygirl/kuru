## Context

Only the local terminal may submit an expansion. The shared driver records the actual draft separately and can admit other clients' plain text. The connector already validates content, alias routing, permissions, size and redaction.

## Goals / Non-Goals

Make server content usable from an ordinary turn with explicit provenance, cancellation and a literal form. Keep the authority of the existing turn. No prompt execution by parts, new gateway controls, multimodal input or protocol revisions.

## Decisions

Use a delimited reference to avoid the file picker. Skip code spans, fences and escaped examples. Parse a prompt's declared name and optional string arguments as a separate command. Only a ready local composer may start a fetch. Reserve F9 for these submissions on native Windows consoles where pasted returns look like Enter.

Use the existing exclusive foreground operation and cancellation path while awaiting connector cleanup. Only queue a successfully prepared draft. Match the expansion to its queue identity, session and unchanged bytes when the driver consumes it. Server-supplied roles and commands have no effect on dispatch. Limit the entire prepared turn to the normal input size.

## Risks / Trade-offs

The raw command can name private addresses or include arguments in the local history. Document that boundary. An affected fetch stops the whole selected message. A user can resubmit with a corrected selection.

## Integration contract

Call the existing connector entry point through the active driver, preserving the session lease, typed permission decision and cancellation signal. No new client capability. Keep the MCP protocol and error projection in connectors.

## Operational surface

The command listing and reference document the syntax, literal examples, submission keys and cancellation. A completed terminal frame and captured provider requests must agree on alias and text. No new service, file or configuration is required.
