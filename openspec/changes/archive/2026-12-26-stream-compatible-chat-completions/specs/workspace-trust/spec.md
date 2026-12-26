## ADDED Requirements

### Requirement: Review a configured Chat Completions destination

Kuru SHALL require the existing workspace review when an automatic project source contributes to the selected Chat Completions route. The approved authority MUST bind the selected connection, protocol, endpoint and optional credential variable to their sources. Approval for another provider or protocol MUST NOT authorize access. Local status SHALL reveal only fixed diagnostic facts.

#### Scenario: A project selects an unkeyed endpoint
- **WHEN** a project chooses a Chat Completions endpoint without an API-key variable
- **THEN** Kuru withholds discovery and inference until authorized
- **AND** editing the reviewed endpoint invalidates prior workspace approval

#### Scenario: Inspect a configured key
- **WHEN** an automatic source chooses the credential variable or endpoint of a named connection
- **THEN** unapproved inspection withholds its environment values
- **AND** after approval local diagnosis distinguishes absent, present and unnecessary key material without sending a request or printing the configured name, endpoint, variable or value

#### Scenario: Reuse private context
- **WHEN** a user switches from Responses to Chat Completions at the same base URL
- **THEN** approval to send private context to one protocol does not authorize the other
- **AND** failures on the selected route leave other routes and subscription credentials untouched
