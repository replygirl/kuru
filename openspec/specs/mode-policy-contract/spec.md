# mode-policy-contract Specification

## Purpose
Define the four existing modes as validated, independently callable role, peering, flow, facing, visibility and memory policies while preserving their authored identities and equal-peer runtime behavior.

## Requirements

### Requirement: Six separable pure mode policies

The core SHALL expose independently callable roles, peering, flow, facing, visibility and memory policy operations in one validated profile for each of the four existing serialized modes. The operations SHALL accept bounded typed inputs and return decisions or plans; they MUST NOT hold provider, tool-host, memory-store or mutable runtime authority. The runtime SHALL retain execution, budgets, permission, private-memory isolation, cancellation and publication authority. P3 SHALL NOT replace the current runtime loops; P8 and P9 will consume all six policy axes.

#### Scenario: Four built-in profiles

- **WHEN** each existing `Mode` resolves its built-in profile
- **THEN** all six components exist, validate, and return decisions equivalent to the current built-in behavior without introducing another shipping mode or focus control.

#### Scenario: Independently replaceable decision

- **WHEN** a test supplies an alternative peering, flow, facing, visibility or memory component
- **THEN** its pure operation can produce a different decision without editing another component, while runtime validation can reject an unauthorized result.

### Requirement: Stable authored roles and equal authority

Built-in role policies SHALL reproduce the existing seed names, roles, stable IDs, instruction bytes, authored order and required-role coverage. Every generated peer instruction MUST retain the canonical equal-peer wrapper; no seed or facing selection SHALL gain supervisor, tool, memory or budget authority.

#### Scenario: Persisted seed identity

- **WHEN** each reference profile generates its seeds
- **THEN** their ordered IDs, names, roles and complete instructions match the pre-extraction golden values byte-for-byte.

#### Scenario: Invalid profile

- **WHEN** a profile duplicates a seed ID, omits authored order or required-role coverage, grants another identity's private history, or emits an invalid namespace
- **THEN** validation rejects it before activation without relaxing runtime invariants.

### Requirement: Current mode decisions remain expressible

The built-in policies SHALL express current all-active-or-targeted
deliberation, direct active-peer routing, one-hop consultation, active-part
relationship membership, target/focus/activation/continuity/authored/stable
facing order, actor-private notes/history, bounded public transcript, exact
namespace layout and candidate-only dreaming plan. P8 SHALL consume Roles,
Peering, Flow and Facing at their existing runtime effect boundaries; P9 SHALL
consume Visibility and Memory there. Runtime validation SHALL retain current
input, required receipts and continuation material, equal peers, budgets,
permission, cancellation, persistence-before-publication and candidate-only
dream authority.

#### Scenario: Caller target and relationship focus

- **WHEN** an explicit target or live focused relationship is selected
- **THEN** the same identity wins with the existing reason, including a focused
  relationship with no draft and only explicitly supplied member
  contributions.

#### Scenario: Equal activation

- **WHEN** multiple successful drafts share maximum activation
- **THEN** the previous completed speaker wins if eligible, otherwise the first
  eligible authored seed wins, otherwise stable ascending ID order wins with
  the existing reason string.

#### Scenario: Isolated context and dream

- **WHEN** an actor or relationship is invoked, or dreaming requests
  consolidation
- **THEN** the runtime validates and consumes only its own private history and
  notes, the bounded public transcript and explicit inbound content, while
  dream writes remain on the runtime-owned candidate until validated promotion.

### Requirement: Pre-extraction behavior baseline

The repository SHALL retain deterministic baseline fixtures for all four modes before P8/P9 extraction. They SHALL compare representative provider requests, peer/relationship deliveries, speaker and reason, targeting, focus, activation, continuity, cold ties, budget outcomes, public/private context and dream fallback at their relevant runtime layer. Normalization SHALL exclude only incidental generated IDs and timing, not semantic differences.

#### Scenario: Scripted four-mode turn

- **WHEN** each built-in mode runs a scripted turn through the current runtime
- **THEN** assertions capture its seed order, request phases and tools, selected speaker/reason, contribution envelope and durable turn outcome for later equivalence comparison.

#### Scenario: Dream and recovery baseline

- **WHEN** a scripted dream proposal fails, succeeds, or is reversed
- **THEN** the baseline records preserved role coverage, candidate-only writes, stable namespaces and later-history-preserving undo without granting a policy mutation authority.

### Requirement: Explicit relationship proposal origin

The Peering relationship operation SHALL receive an explicit proposal origin:
either a direct User/API origin or a Peer origin carrying its checked live
identity and relationship-member context. The User/API path SHALL retain the
current direct relationship behavior without inventing a peer sender. A Peer
origin SHALL remain subject to current-participation validation: its proposer
is a proposed member, or every existing relationship member is proposed.
Canonical relationship identity, distinct active membership, and the two-to-
four member bounds remain runtime-validated.

#### Scenario: Direct user relationship proposal

- **WHEN** a direct user/API request proposes a valid relationship of active
  peers
- **THEN** Peering receives the User origin and may admit the same canonical
  relationship without requiring a synthetic peer identity.

#### Scenario: Nonparticipating peer proposal

- **WHEN** a live peer proposes a relationship without participating under the
  current membership rule
- **THEN** Peering rejects the proposal before relationship publication or
  durable state mutation.

### Requirement: Mandatory explicit input and bounded consolidation validation

Visibility-source validation SHALL require `ExplicitInput` exactly once in an
actor request plan and SHALL continue to reject another identity's private
history or notes. Consolidation-plan validation SHALL accept a unique ordered
subset of the actual live active parts, require nonempty prompt and descriptive
phase text, and bound each participant to at most two proposals. It SHALL run
against the actual topology on every dream; it MUST NOT infer validity from a
profile's seed list. Built-in plans SHALL retain their exact participants,
prompt, phase and two-proposal ceiling.

#### Scenario: Alternate live subset

- **WHEN** an alternate memory policy returns a unique ordered proper subset of
  the actual active parts
- **THEN** validation accepts that plan without changing the built-in plan.

#### Scenario: Missing input or invalid participant

- **WHEN** a source plan lacks `ExplicitInput`, or a consolidation plan repeats
  a participant, names an inactive identity, has blank text or exceeds the
  proposal ceiling
- **THEN** validation rejects it before the runtime reads context or starts a
  dream request.

### Requirement: Independently declared mode statements

Built-in and authored mode policies SHALL resolve from one serializable declaration with named statements on the roles, peering, flow, facing, visibility and memory axes. Each statement SHALL independently distinguish a value, explicit none and omission. Every omitted choice MUST name its applied default in inspection. An explicit none SHALL have defined behavior or be refused. Resolution SHALL preserve every applicable runtime invariant.

#### Scenario: Three distinct standings

- **WHEN** a declaration supplies one value, explicitly declines a second option and leaves a third unstated
- **THEN** inspection preserves those standings and names the third option's default before and after serialization.

#### Scenario: Preflight across policy axes

- **WHEN** independent statements on several axes violate supported choices or runtime rules
- **THEN** one preflight reports all refused statement paths with stable rule names and their origins before activation, session creation or inference.

### Requirement: Human account of disputed choices

Inspection SHALL retain a statement's sources, grounds for contest and declared departure from a framework due to a named rule. A disputed choice SHALL be individually replaceable subject to the same preflight. Claims SHALL NOT enter prompts or influence policy evaluation. An active mode SHALL identify defaults and departures in its event trace without exposing account text.

#### Scenario: Replace one claim

- **WHEN** an author replaces a disputed statement
- **THEN** every unrelated statement and account remains unchanged and an invalid replacement cannot activate.

#### Scenario: Activate a profile with a default and a departure

- **WHEN** the runtime executes under that profile
- **THEN** the event stream identifies the default and departure and no actor receives claim text.

### Requirement: Scoped memory in mode declarations

The reader SHALL support the same shared stores, visibility rules, consolidation plans and development tracks as a validated profile. It MUST reject inconsistent explicit proposal limits and identify independently invalid statements before activation.

#### Scenario: A time-limited restriction

- **WHEN** a serialized declaration withholds a shared store from its reader for a completed-turn interval
- **THEN** the reader loses access for that interval, the request omits the contents and access returns afterward without deleting the store.

#### Scenario: Multiple invalid choices

- **WHEN** invalid store recipients, visibility subjects, consolidation limits and development conditions are declared together
- **THEN** preflight identifies all affected statement paths and releases no profile.
