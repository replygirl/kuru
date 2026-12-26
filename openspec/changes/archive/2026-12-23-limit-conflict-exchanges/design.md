# Design

## Context

A live contradiction can justify one request to test it. A request for peer work and a speaking consultation both expect a response. Counting only one tool would let either member arrange another exchange by changing the tool or reversing the route.

## Goals / Non-Goals

Provide one optional bound on requests between members of the same open relationship. Leave independent contributions, workspace actions, consent, elections, settlements and ordinary budgets alone. Do not interpret natural language as a request for evidence.

## Decisions

- Use `single_exchange` on a conflict rule. An absent or false value gives ordinary behavior. Omitted fields stay out of the serialized rule, preserving previous mode generations. An explicit false remains part of a file's authored wording.
- The runtime already observes checked conflicts at admission and again on accepted changes. Track spending by canonical relationship identity only for opted-in matters in the current turn. A change to the terms, a handoff and a new round do not renew it. A later turn starts from live standing. No durable counter or new fetch is needed.
- Check every applicable open matter before admitting a request. Charge on admission, before exposing a message, ordering a job or asking a peer. Rejection before admission leaves the place available. A failure after dispatch does not renew it.
- A one-way message in deliberation carries a contribution without a required reply. A speaking consultation asks for an advisory reply. A held message does not start a consultation. Other relationship and permission rules still apply. Use the existing checked roster, turn plan and visibility paths.

## Risks / Trade-offs

A guard must not expose the reason for an undisclosed interaction or signal a delivered request that never ran. Keep the refusal generic. A second relationship may involve the same members. Check them together so a refusal cannot consume part of another allowance. Confirm unchanged rights with negative controls and compare route events with the actual provider inputs.

## Operational surface

Mode authors can opt into this rule in an existing relationship declaration. Removing it restores ordinary limits on the next reviewed activation. Existing modes opt out. Nothing changes about the meaning of a stored conflict, and no schema or private protocol changes.
