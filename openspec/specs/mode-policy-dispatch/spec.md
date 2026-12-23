# mode-policy-dispatch Specification

## Purpose
Make mode roles, peering, flow and facing govern actual runtime decisions while preserving the four built-in modes' behavior. Validate policy outputs before dispatch or publication, retain runtime authority over permissions and budgets, and publish each selected profile only with its durable configuration, topology and session.

## Requirements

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

### Requirement: Dream role validation remains runtime-owned

Dream topology validation and undo SHALL use the selected profile's Roles
seeds, required roles, and accepted roles while preserving candidate-only
dream writes, reconciliation, retirement coverage, and reversible undo. P8
SHALL NOT route dream consolidation, visibility, context, namespace, or memory
policy decisions; those remain P9 work.

#### Scenario: Required role retirement

- **WHEN** a dream proposal or undo would leave the selected profile without a
  required role
- **THEN** runtime validation rejects it with no candidate promotion or live
  topology publication.

### Requirement: Speaker lifecycle observation preserves mode authority

After the selected mode policy returns and the runtime validates an eligible speaker, Kuru MAY run the configured `speaker_selected` hook chain with a bounded projection of that selection. Hooks MAY observe or stop dispatch only. They MUST NOT replace the speaker, alter eligibility or reason, request another selection, mutate topology, or grant provider or tool authority. Hook output MUST be validated before any speaker event publication or provider request.

#### Scenario: Speaker dispatch is stopped

- **WHEN** a speaker hook validly stops an otherwise eligible selection
- **THEN** Kuru reports the stopped hook outcome and performs no provider request without selecting a substitute speaker

#### Scenario: Mode-invalid hook result

- **WHEN** a hook attempts to replace the selected speaker or reason
- **THEN** runtime validation rejects the result before speaker publication or dispatch and preserves the mode policy and topology

### Requirement: Added input at a scheduled request

The runtime SHALL offer waiting messages at an existing deliberation batch or speaking request, including the request following settled tools. The flow policy chooses among those recipients, subject to explicit input visibility. Apply pre-turn checks and rewrite provenance under the same operation. Preserve budgets, active requests and external effects. The turn MUST never pause to await user input.

#### Scenario: Mode-directed delivery
- **WHEN** two policies select different eligible recipients for the same correction
- **THEN** only each policy's chosen next requests receive the correction. Invalid recipients never receive it. No additional part, round, tool call or budget is granted.

#### Scenario: Tool in progress
- **WHEN** a message arrives while a tool is running
- **THEN** the tool settles once. The next eligible request includes the checked message alongside its ordinary results.

#### Scenario: Deny or rewrite
- **WHEN** the pre-turn hook denies or rewrites text
- **THEN** denial leaves the current turn running without that message. A rewrite sends only the replacement, including on later history reads. Original text remains the public user entry.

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
