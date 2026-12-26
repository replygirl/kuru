## ADDED Requirements

### Requirement: Reviewed panic sites

Ordinary package lint SHALL reject unreviewed `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` and `unimplemented!` sites outside test code, including platform and delivery tooling. A retained site MUST have a statement-level expectation explaining its invariant. Repository checks MUST reject broader checked-in exemptions and CI MUST lint Linux, Windows and macOS source. The platform's existing unsafe-code boundary and the 95% coverage threshold MUST remain intact.

#### Scenario: A platform-specific unwrap is added

- **WHEN** a shipped branch compiled only on one supported OS adds a bare unwrap
- **THEN** a required lint check for that OS rejects the change, including inside audited interop code

#### Scenario: Test-only captures

- **WHEN** a test function, test-only module, integration target or code compiled only for test support uses a fixture assertion
- **THEN** that assertion is permitted without granting the same permission to shipped code or repository tools

#### Scenario: A suppression outlives its justification

- **WHEN** a manifest, module, item or command flag weakens a required lint, or a statement lacks a meaningful reason
- **THEN** the repository check identifies the policy violation
- **AND** ordinary lint rejects a stale expectation after its call is gone

#### Scenario: A lock was interrupted

- **WHEN** shared state may contain a partial update
- **THEN** the owner refuses unsafe reuse and reports failure or uncertainty through the existing path
- **AND** only state known valid after every intermediate operation may be recovered directly
