# Spec Delta

## MODIFIED Requirements

### Requirement: Policy-owned runtime dispatch preserves built-in behavior

The runtime SHALL validate Roles, Peering, Flow and Facing decisions against the live topology, genuine pending input, nonself active edges, canonical relationships and eligible actors before any effect. A valid target is the sole initial recipient. Mode precedence governs later target and focus decisions. The runtime retains provider and tool execution, accounting, budgets, permission, cancellation, exact retry, persistence before publication and equal authority.

#### Scenario: Four built-in golden dispatches

- **WHEN** deterministic turns exercise target, focus, activation, continuity,
  cold ties, peer delivery, relationships, consultation and authorized peer work in each of
  the four built-in modes
- **THEN** normalized requests, recipients, contributions, speaker/reason,
  activation evidence, limits, event sequence and durable outcome match the
  reviewed current-turn baseline for that mode, with workspace tools available to each participant.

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

### Requirement: Mode dispatch policy seams are effective and bounded

The runtime SHALL accept internal test profiles for existing modes without adding a shipping mode or policy executor. Roles govern seeds and coverage. Flow determines order, eligible participation, direct recipients and sharing. Facing selects an eligible speaking actor and reason. The runtime SHALL constrain later recipients to actual pending work, validate every edge and refuse invented identities, supervisor authority or bypasses of a permission or budget.

#### Scenario: Alternate facing selection

- **WHEN** a test-only Facing policy selects a different live eligible draft
- **THEN** that actor and reason appear in the provider request and typed event,
  with no change to tool permission or execution authority.

#### Scenario: Invalid policy output

- **WHEN** a policy returns an inactive recipient, a nonpending later-round
  recipient, an invalid contribution, or an ineligible speaker
- **THEN** the runtime rejects the result before external dispatch or public
  publication and preserves its prior durable topology.

## ADDED Requirements

### Requirement: Equal workspace execution and bounded handoff

Every acting part SHALL use the same hook, instruction-review, permission, cancellation and settlement path. The runtime SHALL debit transfers and calls against one turn budget, release actor permits while awaiting peers, preserve deterministic mutation order and deliver results as declared. The speaker receives only admitted contributions with their true senders. Passing work or a speaking role MUST NOT expose another actor's private history or confer execution authority.

#### Scenario: A peer acts before selection
- **WHEN** a built-in part outside the eventual speaking role requests a permitted file change
- **THEN** the permission engine evaluates the request and the change, event and journal identify the acting part in each built-in mode.

#### Scenario: A different order
- **WHEN** a validated mode selects a speaker without first collecting drafts
- **THEN** it uses the eligible active recipients and real current evidence, makes no preliminary deliberation calls and invents no draft or report.

#### Scenario: Multiple hops at concurrency one
- **WHEN** a part passes work to another, which acts and passes work to a third
- **THEN** the turn completes without holding an actor permit across the wait, the configured destination receives the result and the budget includes both transfers and each action. Repeating the script reproduces order, senders, results and events.

#### Scenario: Shared budget and permissions
- **WHEN** any actor attempts a denied, approval-required or over-budget operation
- **THEN** denial wins for all actors, a headless approval request returns the structured permission-required result and exhausted tool capacity prevents further execution with a reported limit.

#### Scenario: A turn is cancelled
- **WHEN** cancellation reaches an actor awaiting work, a provider or a native tool
- **THEN** every outstanding wait settles, no further work dispatches and owned children are reaped. A progressing task has no independent wall-clock cutoff.

#### Scenario: A speaking request changes hands
- **WHEN** a mode changes the speaker or the inputs declared for that speaker
- **THEN** the runtime builds a fresh request with only the authorized contributions, current evidence and the actor's own private context. Each shared item names its genuine sender.
