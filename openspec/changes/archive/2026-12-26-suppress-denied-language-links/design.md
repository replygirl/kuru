## Context

Language responses contain both structured locations and human-readable descriptions. A description is untrusted free text, even when the request concerned an allowed file.

## Decisions

Continue filtering the bounded text in one pass before projecting it to the actor. Treat punctuation around local file links as syntax. Preserve the existing placeholder, location count and checked path flow.

## Integration contract

The approved language server continues to speak the same protocol. Its hover fixture supplies a mix of plain text, Markdown and denied locations. Structured locations still require the connector's checked file and language permissions. No new capability or default is added.
