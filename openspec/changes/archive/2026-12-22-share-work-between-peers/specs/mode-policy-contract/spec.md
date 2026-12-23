# Spec Delta

## MODIFIED Requirements

### Requirement: Six separable pure mode policies

Core SHALL expose independently callable roles, peering, flow, facing, visibility and memory policies for each built-in mode. Work and activation choices are bounded data. Policy operations accept typed inputs and return decisions or plans. They MUST NOT acquire provider, tool-host, memory-store or mutable runtime authority. The runtime retains execution, budgets, permission, private-memory isolation, cancellation and publication authority.

#### Scenario: Four built-in profiles

- **WHEN** each existing `Mode` resolves its built-in profile
- **THEN** all six components exist, validate, and return decisions equivalent to the current built-in behavior without introducing another shipping mode or focus control.

#### Scenario: Independently replaceable decision

- **WHEN** a test supplies an alternative peering, flow, facing, visibility or memory component
- **THEN** its pure operation can produce a different decision without editing another component, while runtime validation can reject an unauthorized result.

### Requirement: Current mode decisions remain expressible

Built-ins SHALL support active or targeted deliberation, peer messages and work, explicit contributions, active-member relationships, current-turn selection, private history and notes, bounded public context, existing namespaces and candidate-only dreams. Runtime validation SHALL preserve required input and receipts, equal authority, shared limits, permissions, cancellation and persistence before publication. Mode precedence governs target and focus after initial routing.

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

## ADDED Requirements

### Requirement: Declarative equal-peer work

Each flow SHALL expose independent, closed, serializable choices for order, symmetric workspace tool participation, handoff destinations and relative use, result routing, speaker contributions and background command result and takeover access. Defaults SHALL permit every built-in part to act under runtime permissions and use peers only. Validation MUST reject standing tool privilege, supervision and unavailable worker destinations by statement before activation.

#### Scenario: Peer work by default
- **WHEN** a built-in mode uses the default declarations
- **THEN** every active participant has the same opportunity to use permitted workspace tools, can ask an eligible peer for work and receives no worker authority.

#### Scenario: Explicit worker preference
- **WHEN** a mode describes workers only or mixes workers and peers with declared weights
- **THEN** round-trip serialization preserves the choice and validation identifies the unavailable worker statement before any provider or worker request.

#### Scenario: Invalid privilege or routing
- **WHEN** a declaration attempts a standing exclusive tool role, invalid weights, supervisory authority or an unknown field
- **THEN** loading or validation fails and no profile with that authority becomes active.

#### Scenario: Future background work
- **WHEN** a profile declares which other peers may receive background results and which may take over a command
- **THEN** these independent choices retain their values through serialization without activating a command service.
