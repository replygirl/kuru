## ADDED Requirements

### Requirement: Isolated Windows shell capability probe

A Windows test-only launch probe SHALL require the requested native filesystem and network capabilities before running its controlled fixture, use the established checked standard handles, place the process in the owned Job before its first instruction, and preserve the operating system's refusal on an unavailable host. It MUST distinguish a successful enforcement test from an unsupported capability. A failed or incomplete probe MUST NOT grant application shell authority.

#### Scenario: Native facilities unavailable

- **WHEN** the host cannot construct the requested native security environment
- **THEN** the probe reports the missing capability before the controlled command can run and never retries the launch unrestricted

#### Scenario: Private records and descendants

- **WHEN** stock PowerShell and a nested shell are exercised under the native security environment
- **THEN** the fixture checks its startup and module output, ordinary workspace access, granted and excluded writes, private records, local endpoints and process cleanup against independent controls

#### Scenario: A path rule cannot be expressed

- **WHEN** the probe finds access to a protected component in a new directory beneath a writable root
- **THEN** it reports that workspace-write protection is incomplete and cannot be relied upon for product shell launches
