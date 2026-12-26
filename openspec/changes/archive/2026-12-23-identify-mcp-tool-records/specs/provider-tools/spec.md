## ADDED Requirements

### Requirement: Identify the MCP catalog entry

Live and cached MCP tool specifications SHALL carry a checked alias and original name separately from the unique name. Provider inputs and permission selectors SHALL keep their existing identities. Unsafe identity text SHALL be withheld from projections.

#### Scenario: Two aliases list one original name

- **WHEN** two servers list tools with the same name and one later becomes unavailable
- **THEN** the listings retain their distinct identities and names, and stale status conveys no authority.
