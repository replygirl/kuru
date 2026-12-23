# Spec Delta

## MODIFIED Requirements

### Requirement: Policy-owned runtime dispatch preserves built-in behavior

The runtime SHALL consume the validated Roles, Peering, Flow, and Facing
components of the selected built-in profile for fresh topology seeds, required
role coverage, deliberation recipients, direct peer and relationship admission,
one-hop consultation, shared contributions, and speaker selection. It SHALL
validate every policy result against live topology, actual pending inputs,
nonself active edges, canonical relationships, and eligible speaker rules
before the corresponding event publication, mail enqueue, provider request, or
state change. When the caller supplies a valid explicit target, the initial
recipient set SHALL be exactly that target. The mode SHALL declare how that
target and a live focus constrain subsequent speaker selection. Every choice
MUST respect that declaration, the live roster and the eligible drafts.
The runtime SHALL retain provider and tool execution, P6 permission evaluation,
P7 accounting, budgets, cancellation, exact retry, persistence-before-
publication, and equal-peer authority.

#### Scenario: Four built-in golden dispatches

- **WHEN** deterministic turns exercise target, focus, activation, continuity,
  cold ties, peer delivery, relationships, and one-hop consultation in each of
  the four built-in modes
- **THEN** normalized requests, recipients, contributions, speaker/reason,
  activation evidence, limits, event sequence and durable outcome match the
  reviewed current-turn baseline for that mode.

#### Scenario: Rejected peer policy edge

- **WHEN** a test-only Peering policy denies a formerly valid direct edge
- **THEN** the runtime produces the existing truthful refusal before mail,
  delivery event, recipient provider request, or tool side effect occurs.

#### Scenario: Flow suppresses consultation

- **WHEN** a test-only Flow policy returns no recipient for a speaking
  consultation
- **THEN** no consultation is enqueued or reported delivered, while the
  existing turn and tool budget behavior remains bounded.

#### Scenario: A policy redirects an explicit target

- **WHEN** a policy selects a different initial recipient for a valid
  explicit target or violates its own declared speaker precedence
- **THEN** the runtime refuses that selection before sending the targeted
  input to an unrelated actor.

#### Scenario: A mode favors activation over focus

- **WHEN** an automatic-first mode receives valid current evidence from a different eligible draft
- **THEN** the runtime admits its declared choice and still validates the live actor before dispatch.
