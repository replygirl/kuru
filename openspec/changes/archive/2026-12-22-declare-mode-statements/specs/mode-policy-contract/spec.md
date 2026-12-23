# Spec Delta

## ADDED Requirements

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
