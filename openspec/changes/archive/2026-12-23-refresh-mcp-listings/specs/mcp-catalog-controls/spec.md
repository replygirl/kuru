## ADDED Requirements

### Requirement: Refresh changed MCP offers at inference boundaries

Kuru SHALL refresh a changed MCP alias before the next provider offer using the existing checked listing, permission and route publication path. It MUST preserve unchanged aliases and the exact identity of each in-flight proposal and its associated hooks. A failed refresh follows the same retained-session and stale handling as explicit discovery.

#### Scenario: A tool changes its own server listing

- **WHEN** a tool call reports that its alias changed and returns a confirmed result
- **THEN** Kuru settles that call under its original offer, relists the changed alias before the next provider wave and advertises the resulting permitted tools without contacting unchanged aliases

#### Scenario: A second change races refresh

- **WHEN** a new notification arrives during an outstanding listing operation
- **THEN** it remains pending for the next offer boundary, and no wave waits for an unending series of relistings
