## ADDED Requirements

### Requirement: Consistent session reads and advancing history operations

The private service SHALL admit bounded catalog and transcript reads on the owning immutable read handle and refuse foreign or expired handles. History operations MUST detect silence without a fixed total while verified predecessor reads advance. A progress report MUST NOT be accepted as a completed result, durable receipt or grant of authority.

#### Scenario: Progress beyond the usual operation silence interval
- **WHEN** a public history operation completes successive predecessor reads across that interval
- **THEN** the attached client receives the checked result, and losing the owner or ceasing progress cannot masquerade as a successful result
