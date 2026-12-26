## ADDED Requirements

### Requirement: Review the exact package before activation

Kuru SHALL bound and validate declared package contributions, show the package identity, source, digest and every contribution and require approval for the exact content before installation or update. It SHALL reject unsupported declarations. Installation MUST NOT grant a tool permission.

#### Scenario: Digest no longer matches

- **WHEN** the source changes after review and a caller supplies the prior digest
- **THEN** the operation fails without publishing the change

#### Scenario: Explicit approval

- **WHEN** a user approves a valid local package by its presented digest
- **THEN** inspection reports the accepted identity, digest, source and contributions

### Requirement: Activate checked user extensions

Kuru SHALL provide enabled package skills, commands, themes and declarative modes to their existing consumers as user input. It SHALL enforce the ordinary validation, scope and precedence rules and SHALL withhold changed or unapproved installed material.

#### Scenario: Use a reviewed declaration

- **WHEN** a new invocation captures its configuration after installation
- **THEN** it can discover and use each accepted declaration through the native catalog

#### Scenario: Workspace precedence

- **WHEN** a reviewed workspace supplies a skill with the same name
- **THEN** the project skill takes precedence under the ordinary workspace review

### Requirement: Manage packages without touching memory

Users SHALL be able to list, inspect, update, disable and remove packages without opening a provider or mutating session state. The documented package format SHALL follow semantic versioning. Breaking changes MUST be described in release notes.

#### Scenario: Withdraw contributions

- **WHEN** a user disables or removes a package
- **THEN** later launches no longer receive its contributions
- **AND** prior sessions and retained history stay intact
