## Context

The CLI already retains local profile selection. It also knows whether the invocation declared the private data base explicitly. The existing purge confirmation keeps paths private by leaving the final --data-dir argument for its owner to supply.

## Decisions

Use the same incomplete-by-design suffix for commands that must reopen the selected store. Share the formatting of a review or account instruction. Preserve short commands when no explicit base was selected. A page hint changes only the cursor on the existing invocation.

## Operational surface

People see this text on a refused command, in human-readable diagnostics or in check-in history. Repeating a command without supplying its missing base must fail at argument parsing before authentication, approval or conversion. Never interpolate a filesystem path into shell input.

## Risks / Trade-offs

The user supplies the path again when moving between commands. Retain existing one-time workspace approval and all non-interactive failure exits.
