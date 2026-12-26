## ADDED Requirements

### Requirement: Attested embedded engine identity

For each supported target, Kuru SHALL authenticate the exact compressed Dolt archive in the final executable against the compiled commit's inventory and pins before signing a Kuru statement. The statement SHALL distinguish upstream pin matches from Kuru builds and preserve the compiling run for a reused build.

#### Scenario: Cached Windows ARM64 engine

- **WHEN** a Release run selects a cached, pin-verified engine
- **THEN** its statement cites the build receipt retained with those exact bytes and the source recipe
- **AND** a missing, malformed or mismatched receipt cannot supply a compilation claim
- **AND** a cache hit never attributes compilation to the consuming job

#### Scenario: Upstream archive

- **WHEN** an executable carries a verified upstream ZIP or compressed tar
- **THEN** the statement binds the target and pinned archive and executable digests to that final Kuru archive
- **AND** it reports Kuru's observation without claiming an upstream signature

#### Scenario: Ambiguous engine evidence

- **WHEN** a final executable lacks its pinned embedded archive, contains it more than once, exhausts the inspection budget or disagrees with the claimed engine
- **THEN** the candidate cannot pass provenance verification
- **AND** no request for missing engine bytes occurs at installation or first use
