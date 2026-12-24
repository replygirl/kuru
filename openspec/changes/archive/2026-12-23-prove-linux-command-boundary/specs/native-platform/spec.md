## ADDED Requirements

### Requirement: Isolated Linux restriction proof

The platform package SHALL provide a Linux test-support launch proof that exercises native restrictions before starting a fixture command. The probe SHALL run without extra capabilities or host policy changes. Startup failure SHALL keep the requested command from running. No application entrypoint SHALL infer support from successful compilation or kernel version alone.

#### Scenario: Native file operations
- **WHEN** a fixture and its descendants use files in a workspace with a private subtree, an extra directory and an unlisted location
- **THEN** read-only admits ordinary reads and refuses persistent writes
- **AND** workspace-write admits ordinary reads, creation, replacement and removal in its writable trees only
- **AND** neither grants private data, protected names, symlink access to them, or writes through another name for a protected file.

#### Scenario: Local service and owner
- **WHEN** a restricted fixture attempts a local socket or loopback connection or tries to leave the owned group
- **THEN** those operations fail regardless of outbound network selection
- **AND** the original group owner can cancel the fixture and its descendants.

#### Scenario: Network disabled
- **WHEN** outbound network is disabled
- **THEN** the command cannot contact a separate host either.

#### Scenario: Enforcement unavailable
- **WHEN** the process cannot establish the required kernel policy, validate the declared roots or establish its private channel
- **THEN** the startup response indicates a refusal with no command acknowledgment or file effects
- **AND** native test output distinguishes unsupported hosts from successful enforcement.
