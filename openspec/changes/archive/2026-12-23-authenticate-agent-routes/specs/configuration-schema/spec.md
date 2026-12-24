## ADDED Requirements

### Requirement: Static external agent header references

The published configuration schema and parser SHALL support bounded `external_agent_headers` entries mapping each configured agent alias to HTTP field names and portable environment variable names. Existing `external_agents` URL strings remain valid.

#### Scenario: Invalid routes and names

- **WHEN** an alias is absent, a credentialed route is insecure, or a header is invalid, reserved or duplicated ignoring case
- **THEN** the parser refuses configuration without echoing a field value

#### Scenario: Secret-free configuration

- **WHEN** a valid route is inspected or projected
- **THEN** no resolved environment value appears in configuration or approval output.
