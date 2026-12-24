# Design

## Context

Selection already identifies which peer may speak. A silent unit may raise or attenuate a target's activation, and the speaker may receive a checked set of attributed contributions. None of these alone describes how the answer appears or gives the person a complete account of the influences on it.

## Goals / Non-Goals

**Goals**

Preserve speaker identity, expose typed public attribution and separate personal inspection from actor-visible content. Limit a public exchange to its two named speakers. Make passive observation available without allowing it to become part of the conversation.

**Non-Goals**

No new speaker election, ability grant, clinical interpretation, multimedia output, rewriting of contributions or changes to built-in casts. Relationship-specific presentation stays with the existing relationship policy.

## Decisions

1. Extend the checked declaration. Reuse the existing silent-unit effect, strength and target to avoid two competing activation calculations. A descriptive image is a named influence. It never appears as an invented statement.
2. Keep the chosen speaker and all original messages. Add bounded presentation metadata and surface it alongside the answer. Distinguish a public setting from the reported activation and keep every effective driver inspectable by the person. Never attach the driver list to another actor's input.
3. A public two-way exchange requires checked peer routing and an available participant. Give the second speaker the public first response with its authorship and a single opportunity without tools. Private deliberation cannot serve as either public answer.
4. Keep face choice in the selected session. Store the reply record in the existing turn journal with a short reference to the last settled turn. Completed retries use that record. Changing a face cannot change an earlier record.
5. Separate observation from dispatch. When explicitly requested, send one isolated process-only or public-content request using the existing provider, accounting and cancellation paths. No transcript history, instructions from other units, model tools or inbound suggestions can enter a process-only view. Display the result only to the person.

## Risks / Trade-offs

- A role name or provider output can resemble a trusted label. Use typed, bounded identifiers and existing terminal escaping. Attribute every public segment explicitly.
- A switch or retirement can invalidate a participant. Recheck active identity, the selected mode, permissions and budgets before sending anything. Never substitute a private draft.
- A provider may invent a tool call during observation. Reject that result without executing the call or adding content to future turns. Record actual usage.
- Legacy and unconfigured modes keep the ordinary single public speaker and incur no extra provider call or memory read.

## Migration Plan

All added settings and state are optional. A historical reply without recorded evidence reports that absence. Read public attribution only from the selected session and never reconstruct it from the current topology.

## Open Questions

None.

## Operational surface

The optional user command reaches the selected inference provider only when observation is declared. Existing provider credentials, usage accounting, timeouts and cancellation apply. There is no new service, credential or tool host.

## Integration contract

The existing CLI run handler and the headless event writer own the public answer. No new HTTP route or SDK is introduced. Text includes the bounded speaking label when configured. The existing tagged event list carries the presentation in JSON. The versioned public stream exposes a bounded label on its completed record for configured output. The speaker field remains the selected actor's string ID. A second public participant, a represented identity and the session-local turn reference remain distinct typed fields. Operator-only driver details stay out of the public stream.

Fixtures exercise real terminal frames, captured provider requests, typed tool refusals, journal round trips and the headless writer. Missing historical metadata stays absent, invalid event data is withheld, and ordinary answer bytes and default stream records remain unchanged.
