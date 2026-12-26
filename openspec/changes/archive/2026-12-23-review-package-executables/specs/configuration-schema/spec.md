## ADDED Requirements

### Requirement: Package expectation schema

The published configuration schema and parser SHALL accept a bounded map of package names to exact lowercase SHA-256 digests.

#### Scenario: Invalid declaration

- **WHEN** a package declaration contains a location, invalid name or noncanonical digest
- **THEN** the declaration fails validation without fetching any content
