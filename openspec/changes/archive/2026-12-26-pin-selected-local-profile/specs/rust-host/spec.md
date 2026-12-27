## ADDED Requirements

### Requirement: Pin a local user on the Rust builder

A Rust host SHALL be able to select a local user, including default, before preparing a launch. Validation and selection MUST follow the same precedence as the CLI. The data directory supplied by the host is the base for the chosen user.

#### Scenario: Pin the original store

- **WHEN** a host pins default while another user is remembered
- **THEN** it opens the original settings and data without changing the selection for other launches

#### Scenario: Invalid selection

- **WHEN** a Rust host provides an invalid user name
- **THEN** preparation fails before configured activity or opening a store
