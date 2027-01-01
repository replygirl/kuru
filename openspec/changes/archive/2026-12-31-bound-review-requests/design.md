# Design

## Context

The provider compares recipient identity with parsed URLs. Reviewer selection still compares the raw configuration spelling. A context estimate cannot cap generated tokens on a compatible server.

## Decisions

Compare official endpoint URLs with the connector's URL validation, preserving path, port and query semantics. Include the output limit when building isolated Responses request bodies. Use the existing reserved token count at the selected effort.

## Integration contract

The ChatGPT subscription wire contract remains separate. Normal chat requests retain their existing parameters. No new model or recipient is introduced.

## Risks / Trade-offs

A compatible server may refuse a field. Use ordinary human approval on rejection and keep the single-attempt rule.
