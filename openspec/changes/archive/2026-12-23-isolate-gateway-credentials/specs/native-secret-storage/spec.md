# Gateway credentials

## ADDED Requirements

### Requirement: Isolated messaging gateway credentials

Kuru SHALL store a gateway credential only in a dedicated native service with a distinct item marker and an opaque account. Operations MUST be noninteractive and generation checked. Missing, locked or inaccessible stores cannot trigger credential discovery in another service or a plaintext fallback.

#### Scenario: Same account in two services

- **WHEN** the gateway and subscription services receive the same synthetic account
- **THEN** native lookup and replacement affect only the requested service
- **AND** a record or reservation from another service cannot authorize a mutation.

#### Scenario: An old generation or unavailable service

- **WHEN** replacement or deletion uses stale evidence or a native service cannot open
- **THEN** the operation fails with its classified native error
- **AND** no current generation is silently replaced or recovered from a file.
