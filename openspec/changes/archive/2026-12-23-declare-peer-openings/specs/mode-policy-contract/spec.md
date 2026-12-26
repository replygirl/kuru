## ADDED Requirements

### Requirement: Bounded openings, task registers and current bids

A profile MAY independently declare a short per-identity register, invitation preferences, a reasoned current bid, focus on a current tie and passing before reply text. Resolution SHALL refuse unknown subjects, unsupported choices and unbounded declarations with an attributable rule. A reference profile SHALL retain its authored roles and earlier decisions.

#### Scenario: A declaration round trip

- **WHEN** a mode selects an opening preference or a register for a known voice
- **THEN** serialization preserves its effects and choice of sources
- **AND** a new statement participates in the recorded profile generation

#### Scenario: A requested capability exceeds the opening policy

- **WHEN** a mode asks for an unknown peer, extra authority, unbounded cues or an invalid register
- **THEN** validation names the failing choice and rule before any actor runs
