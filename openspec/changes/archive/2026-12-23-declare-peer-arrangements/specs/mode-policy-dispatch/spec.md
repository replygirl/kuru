# Spec Delta

## ADDED Requirements

### Requirement: Bounded opportunity in ranked groups

An authored order SHALL narrow automatic participation to the first available tier, permit fallback after failure and re-admit peers according to the declared return. The runtime SHALL report the rule at each move. Explicit targets, active focus, eligibility, work limits and grant checks SHALL retain their force.

#### Scenario: A lower tier comes forward

- **WHEN** the first tier fails to draft and a budgeted second attempt is available
- **THEN** the second tier can speak, the third remains in reserve and the next eligible turn returns as declared.

### Requirement: Directed reach with recorded strength

A mode SHALL be able to constrain peer delivery between particular units or regions through directed distance and strength, in addition to existing access checks. A declared strength change from a completed turn SHALL be recorded with the session and applied once. No distance or strength SHALL widen a denied route.

#### Scenario: Differing pair strengths

- **WHEN** two runs differ only in strength across one directed boundary
- **THEN** the same attempted delivery can pass or be withheld, independent of the reverse direction.

#### Scenario: Resume after a change

- **WHEN** a recorded event changes strength and the session is reopened
- **THEN** the resulting link applies to later work and a retry of the recorded turn cannot change it twice.
