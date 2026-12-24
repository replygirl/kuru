# Spec Delta

## MODIFIED Requirements

### Requirement: Mode dispatch policy seams are effective and bounded

The runtime SHALL accept internal test profiles for existing modes without adding a shipping mode or policy executor. Roles govern seeds and coverage. Flow determines order, eligible participation, direct recipients and sharing. Facing selects an eligible speaking actor and reason. Later recipients MUST have pending work or a declared invitation through a newly active relationship. Validate edges and refuse invented identities, supervisor authority and permission or budget bypasses.

#### Scenario: Alternate facing selection

- **WHEN** a test-only Facing policy selects a different live eligible draft
- **THEN** that actor and reason appear in the provider request and typed event,
  with no change to tool permission or execution authority.

#### Scenario: Invalid policy output

- **WHEN** a policy returns an inactive recipient, a later recipient lacking
  both pending work and an authorized relationship invitation, an invalid contribution, or an ineligible speaker
- **THEN** the runtime rejects the result before external dispatch or public
  publication and preserves its prior durable topology.

### Requirement: Equal workspace execution and bounded handoff

Every acting part SHALL use the same hook, instruction-review, permission, cancellation and settlement path. The runtime SHALL debit transfers and calls against one turn budget, release actor permits while awaiting peers, preserve deterministic mutation order and deliver results as declared. Only admitted contributions reach a speaker. The runtime records each true sender. Passing work or a speaking role MUST NOT expose another actor's private history or confer execution authority.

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
- **THEN** the runtime builds a fresh request with only the authorized contributions, current evidence and the actor's own private context. An item names its genuine sender only where attribution is authorized.

## ADDED Requirements

### Requirement: Deterministic and bounded participation

Before dispatch the runtime SHALL resolve the mode's shape and validate its initial recipients against live eligible actors. Deterministic inputs MAY include a target, focus, relationships, waiting mail, previous speaker, authored order, declared historical activation with its completed turn and missed turns. Skips MUST preserve identity, memory and accepted mail. A grant of a later place MUST respect the declared scope and turn budgets.

#### Scenario: The same pool uses all three shapes
- **WHEN** a mode requests all, a shortlist of one, a shortlist larger than the pool or facing-only
- **THEN** only the named recipients deliberate. Facing-only starts with an eligible speaking choice, without an invented draft or a prior signal counted as current.

#### Scenario: Reentry and direction
- **WHEN** a part misses turns under an addressed-only or missed-turn rule
- **THEN** it can be targeted immediately, returns through the declared rule and never receives an unrequested private draft or a failure for being skipped.

#### Scenario: A mode switches between facing-only and a shortlist
- **WHEN** a turn makes no shortlist decision and a later turn resumes one
- **THEN** only missed shortlist decisions count toward the declared return rule. A no-draft turn can neither put the entire pool on hold before the first shortlist nor release held actors.

#### Scenario: Late mail, relationships and explicit peer work
- **WHEN** another actor is addressed or its relationship becomes active during deliberation
- **THEN** only authorized invitations run. An initial bound can admit a late actor. A whole-turn bound includes every distinct deliberating actor, even on a peer task. Advisory consultation takes no place and consumes its normal budget.

#### Scenario: Repeated selection and shared limits
- **WHEN** a stored state and scripted completions are replayed with different completion timing
- **THEN** participant order, join causes, speaker and limit status agree. An exhausted budget records a limit without choosing a different shape.

### Requirement: Selected contribution delivery

The runtime SHALL validate the mode's contribution selection against genuine drafts, speaker inputs and applicable peering and visibility checks. Each admitted item and their combined delivery MUST be bounded. Delivery MUST retain true sender evidence while respecting attribution restrictions. No unselected draft or unrelated private history or note may join the speaking request.

#### Scenario: A restricted set of senders
- **WHEN** a declaration selects two contributors, one anonymous, while other actors supply drafts and private notes
- **THEN** the speaker sees only authorized items with permitted attribution, the runtime records both real senders and malformed selections are refused.
