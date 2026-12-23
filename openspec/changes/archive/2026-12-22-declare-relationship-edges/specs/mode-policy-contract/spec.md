## ADDED Requirements

### Requirement: Mode-specific relationship decisions

Each admitted relationship kind SHALL have a validated membership rule, bounded instruction, contribution presentation, member sides, address constraints and lifecycle. The runtime MUST refuse invalid declarations, substituted proposals and invalid attributions before dispatch. Only actual visible contributions may enter the relationship request, preserving attribution when identities are visible and preserving anonymity otherwise.

#### Scenario: Presentation and isolation

- **WHEN** the mode selects a kind with a distinct instruction and member presentation
- **THEN** the real request uses that instruction and presentation, and includes neither unrelated contributions nor any member's private history or notes.

#### Scenario: Invalid edge

- **WHEN** a mode supplies an invalid instruction, membership, direction or contribution
- **THEN** the invalid decision cannot authorize a request or a new relationship.
