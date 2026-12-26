## ADDED Requirements

### Requirement: Reserve a tree containing one checked directory

The platform SHALL allow a checked private directory to be identified exactly while excluding its entire enclosing storage tree from ordinary filesystem operations. The tree MUST contain the selected path and retain its existing structural ancestors.

#### Scenario: Missing private path

- **WHEN** a reservation is made before the selected directory exists
- **THEN** user files elsewhere in the reserved tree remain excluded before and after that directory is created
- **AND** unrelated paths remain available

#### Scenario: Verify the selected root

- **WHEN** the caller checks a directory for a private operation
- **THEN** only the retained selected directory qualifies, including when a sibling has a matching layout
- **AND** replacing an observed ancestor cannot transfer the reservation
