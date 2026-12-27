# Design

## Context

A served MCP client may select a retained conversation independently of today's default mode. Both its catalog record and a new launch can name a file. An unconditional lookup in the closed list of shipped profiles panics in either case.

## Decisions

Use the same mode catalog as a normal reviewed launch. Retain the existing driver while checking the selected conversation, the current membership and the active recipient. Check the resolved owner against the published storage location. New mail cannot adopt a file, change a composition or migrate a layout.

## Risks / Trade-offs

- [Lost reply] → Check the existing exact acknowledgement before requiring a current definition. Never infer delivery from a missing record.
- [Stale recipient] → Keep configuration, member and storage checks ahead of session creation or message persistence. Require an ordinary reviewed launch to establish or update a file-backed membership.

## Integration contract

The independently permissioned MCP `remember` operation retains its input, output and permission contract. The tests use exact file snapshots and isolated project stores. Only the selected private history and its atomic proof can change on a new admitted delivery.
