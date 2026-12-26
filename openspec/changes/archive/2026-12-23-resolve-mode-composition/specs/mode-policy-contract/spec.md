# Spec Delta

## ADDED Requirements

### Requirement: Deterministic whole-profile composition

The core SHALL resolve two or more distinct, bounded member contributions into one complete profile before runtime admission. It SHALL require explicit sources for parts, a provider for each of the six axes and declared precedence for competing choices. The resolved profile MUST pass the ordinary whole-set checks. No model can change its precedence.

#### Scenario: Two role sets share a label
- **WHEN** two part contributors have the same role label
- **THEN** their roles remain distinguishable by member and require separate coverage, and a repeated durable ID refuses the set.

#### Scenario: Resolve a memory-only member
- **WHEN** an explicit axis contribution supplies memory decisions without parts
- **THEN** the resolver retains those decisions without adding a part, borrowing any missing axes or granting access to another member's history.

#### Scenario: Limit an actor's context
- **WHEN** precedence assigns a visibility rule to one named actor
- **THEN** that rule controls its own request alongside the other actors' effective rules within the same turn.

#### Scenario: Combine otherwise valid members
- **WHEN** the total roster, order, centre, access rules, namespaces or consolidation plan violates a mode invariant
- **THEN** resolution names the members and failed rule before a session or provider request starts.

#### Scenario: Explain a combined choice
- **WHEN** inspection or version calculation reads a resolved composition
- **THEN** the declared contributions, precedence, member generations and effective identity policies participate in its record and single profiles retain their previous representation.
