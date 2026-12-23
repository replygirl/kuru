## ADDED Requirements

### Requirement: Active relationships constrain addressed work

An active relationship SHALL apply its declared side, direction and addressing restrictions to member and outside traffic in addition to live identity, visibility, delivery and tool checks. The sender MUST learn of refusal. A change of side MUST preserve the canonical ID, namespace and existing relationship history. The declared lifetime, accepted cues and current reports SHALL feed activation and the normal facing order without introducing another selection or a privileged actor.

#### Scenario: Reverse and release a directed edge

- **WHEN** an active directed pair exchanges messages in both directions and subsequently changes sides
- **THEN** the disallowed sender learns of the refusal, reversing the sides reverses the allowed direction without changing identity, and release removes the temporary restriction.

#### Scenario: A relationship yields

- **WHEN** a current cue or state report satisfies a declared lifecycle condition
- **THEN** the corresponding activation, yield or end takes effect under the mode's stated precedence and completed-session rules.
