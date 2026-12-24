## ADDED Requirements

### Requirement: Optional dream digests

A mode MAY request a bounded private digest through `memory.digests`. The declaration SHALL specify a count threshold or a set of fresh finding codes and explicitly choose whether to substitute. An absent or disabled declaration MUST permit neither a pass nor substitution.

#### Scenario: Count pressure

- **WHEN** one participant exceeds the declared number of eligible uncovered records and a second remains at that number
- **THEN** only the first can receive a digest request

#### Scenario: A new checked finding

- **WHEN** a participant records a declared finding during ordinary work
- **THEN** the next eligible dream can use that version once for that participant
- **AND** a rejected candidate leaves the version available

#### Scenario: No declaration

- **WHEN** an existing mode makes its ordinary dream request
- **THEN** no digest tools, source records or calls are added by default
