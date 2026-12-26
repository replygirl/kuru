## ADDED Requirements

### Requirement: Inspect MCP resources and prompts

Discovery SHALL list the tools, resources and prompts an enabled, admitted MCP server advertises, including on a server with no tools. Each listing uses bounded pagination, checked metadata, isolation and the alias's existing transport and cache. Inspection SHALL distinguish server aliases, exact addresses, prompt names and argument descriptions, without fetching any content.

#### Scenario: A server offers only resources and prompts

- **WHEN** such a server connects over stdio or Streamable HTTP
- **THEN** Kuru requests the advertised lists, includes both in catalog inspection and never requests tools or a body

#### Scenario: Unavailable or changing content

- **WHEN** a list changes, fails validation, is unavailable or a prior cache record lacks this contract
- **THEN** Kuru refreshes only affected aliases under existing bounds, treats incompatible cache data as a miss and keeps unavailable metadata separate from live offers
- **AND** one failed alias cannot remove another's listings or revive its own authority through cache data
