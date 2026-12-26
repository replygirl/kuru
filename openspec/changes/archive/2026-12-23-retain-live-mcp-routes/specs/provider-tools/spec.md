## MODIFIED Requirements

### Requirement: Alias-local MCP availability

MCP discovery SHALL validate and publish each configured server alias as one complete unit. Initialization, every catalog page, tool calls, close, and alias-state publication MUST be serialized as logical operations per alias without serializing independent aliases. A failed or cancelled call MUST NOT be automatically resent. A session-bound HTTP 404 MAY restore availability only through fresh, completely validated discovery.

#### Scenario: Alias discovery or dispatch fails

- **WHEN** an alias encounters a start, initialization, catalog transport, pagination, size or schema failure or a call transport or protocol failure after possible dispatch, including caller cancellation, without conclusive evidence supporting continued use of its preceding live catalog
- **THEN** Kuru MUST mark only that alias unavailable, omit its live tools, report fixed alias-specific status and reject use of its previous routes until a complete catalog operation validates and republishes that alias

#### Scenario: One failed alias does not abort the turn

- **WHEN** catalog discovery visits one unavailable server and one healthy server in either configured order
- **THEN** the provider receives built-in and healthy-server tools, receives none from the failed alias, and the runtime records fixed unavailable metadata for that alias outside provider prompts, conversation messages, and authored notes

#### Scenario: Invalid partial catalog is not published

- **WHEN** one alias returns valid pages followed by a malformed, repeated, oversized, or otherwise invalid page
- **THEN** none of that alias's candidate tools becomes advertised or callable and another alias's published routes remain intact

#### Scenario: Ambiguous call is not replayed

- **WHEN** a server receives a tool call and the response fails without recoverable session expiration or the caller disappears before completion
- **THEN** Kuru sends that call at most once, marks the alias unavailable, and rejects another call on its prior route without network or stdin dispatch until explicit successful rediscovery

#### Scenario: Application error keeps the alias healthy

- **WHEN** a server completes a tool call with `isError=true`
- **THEN** Kuru MUST keep the session healthy and return its recognizable-secret-projected useful content and later calls may use the same healthy session

#### Scenario: Expired listing or call

- **WHEN** a listing or call request carrying an MCP session ID receives HTTP 404
- **THEN** Kuru abandons that ID, initializes at most one fresh session without it and restarts the entire filtered listing before publishing routes. A failed call stays failed and later calls can use only newly validated routes.

#### Scenario: Replacement session refused

- **WHEN** initialization or listing fails during session replacement
- **THEN** the alias stays unavailable, the previous routes cannot dispatch and other aliases remain usable

#### Scenario: Refused refresh on an intact session

- **WHEN** an already live alias answers a listing with a matched RPC rejection or invalid listing data, its checked session and authority remain unchanged and every prior route still agrees
- **THEN** Kuru MAY keep the complete previous offer live, report a fixed refresh diagnostic and refuse every newly proposed route until a complete successful listing
- **AND** a credential fault, lost session, broken transport, ambiguous RPC response, cancellation or failed tool dispatch cannot qualify for this exception
