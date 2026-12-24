## MODIFIED Requirements

### Requirement: Stable authored roles and equal authority

Built-in role policies SHALL reproduce the existing seed names, roles, stable IDs, instruction bytes, authored order and required-role coverage. Every seed invoked through the provider MUST retain the canonical equal-peer instruction. A unit with no declared voice MUST have no peer instruction, private memory or provider invocation. Neither a centre, a container nor a facing selection SHALL grant supervisor, tool, memory or budget authority.

#### Scenario: Persisted seed identity

- **WHEN** each reference profile generates its seeds
- **THEN** their ordered IDs, names, roles and complete instructions match the pre-extraction golden values byte-for-byte.

#### Scenario: Invalid profile

- **WHEN** a profile duplicates a seed ID, omits authored order or required-role coverage, grants another identity's private history, or emits an invalid namespace
- **THEN** validation rejects it before activation without relaxing runtime invariants.

## ADDED Requirements

### Requirement: Kinds, centres and containment

A profile SHALL support person-like parts and declared state, process or drive units with a bounded degree and effect, and SHALL distinguish an optional peer voice. It SHALL admit a member centre, an outside centre with a degree, or no centre for the roster and for a contained group. Each unit MUST have at most one parent. A centre MUST NOT grant authority. Invalid kinds, cyclic containment and requests to combine private histories MUST be refused by statement and rule.

#### Scenario: Round trip

- **WHEN** a profile with a voiced part, a state and an external centre is serialized and restored
- **THEN** the state retains its degree and influence, the centre remains outside membership and no actor or storage authority is conferred by either designation.

#### Scenario: Forbidden structure

- **WHEN** a profile claims control for a centre, tries to merge histories or introduces a cycle
- **THEN** validation refuses the relevant declaration before activation.
