# Design

## Context

Built-in role order and role coverage come from the seeds. Current profile validation checks that implementations respect runtime limits but reports only the first problem. The four built-ins already have reviewed current-turn activation behavior.

## Goals / Non-Goals

Resolve each supported statement into an existing pure policy. Keep distinct author intent, default provenance, human commentary and runtime authority. Leave file discovery and new framework content to their own changes.

## Decisions

Use a closed declaration envelope with named choices. Missing entries select recorded defaults. Explicit none must have a defined effect or be refused. Typed decoding and semantic checks collect independent refusals in a deterministic order. Use the existing role, flow, facing, peer, visibility and memory evaluators and validate their results at the existing runtime checks. A second execution path would risk policy drift.

Claims and citations belong to the inspection record. A contested replacement constructs a new declaration and validates the complete result before returning it. An attributed departure names a relevant rule. Only bounded identifiers reach events.

## Risks / Trade-offs

Avoid repeated parsing on the built-in path by caching only immutable reference profiles. Never cache user policy instances or session state. Cross-check defaults, canonical identity bytes, authority, isolation and deliberate refusals with round trips and scripted runtime behavior.

## Behavior delta

A mode can disable discretionary contact, draft sharing, historical visibility or membership suggestions and independently change current activation choices. Mandatory current input, private isolation, valid identities, coverage, budgets and permission enforcement remain runtime rules. Built-ins retain their approved outcomes and requests.

## Operational surface

The existing event stream and terminal trace carry the active mode's default and departure identifiers. No bind address, external account, private store format or provider setting changes.
