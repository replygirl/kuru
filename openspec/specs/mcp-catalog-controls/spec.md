# mcp-catalog-controls Specification

## Purpose
Define how Kuru activates, filters, caches, and reports configured MCP tool catalogs while keeping persisted discovery metadata separate from live routing and execution authority. It also bounds environment-referenced static HTTP headers and the shared CLI/TUI status projection without adding a credential store or broader MCP session control plane.

## Requirements

### Requirement: MCP servers are admitted and filtered before activation

Kuru SHALL treat each configured MCP server's enabled state and original-tool-name filters as activation policy. A disabled alias MUST NOT spawn, connect, resolve header values, or publish cached tools. A denied tool MUST be omitted, deny matches MUST take precedence over allow matches, and a non-empty allow set MUST omit every unmatched tool before route or provider-facing tool construction.

#### Scenario: Disabled server is inspected
- **WHEN** a configured MCP alias is disabled and the user or runtime requests the tool catalog
- **THEN** Kuru reports the alias as disabled without starting its process, opening its endpoint, resolving its header references, publishing its cached tools, or creating an executable route

#### Scenario: Allow and deny globs overlap
- **WHEN** one original MCP tool name matches both an allow glob and a deny glob
- **THEN** Kuru omits that tool from the live and cached projections and cannot route a call to it

#### Scenario: Nonempty allow set is selective
- **WHEN** an enabled server has at least one allow glob
- **THEN** only original tool names matching an allow glob and no deny glob enter its catalog

### Requirement: Cached MCP catalogs remain metadata only

Kuru SHALL persist only bounded, versioned, owner-private MCP discovery metadata bound to the exact configured alias, canonical workspace authority context, endpoint, filters, and static-header authentication context.

#### Scenario: Read discovery data between connections
- **WHEN** Kuru encounters an MCP catalog retained from a prior connection
- **THEN** Valid cached metadata MAY be projected as explicitly stale after live discovery fails, but it MUST NOT create a live route, satisfy an availability check, or grant execution. Incompatible, over-limit, malformed, or context-mismatched cache state MUST fail closed for stale projection while a normal authorized live discovery remains able to replace it.

#### Scenario: Restart while a server is offline
- **WHEN** a previously discovered enabled server is unavailable after restart and its cache entry is valid for the current authority context
- **THEN** Kuru projects the filtered metadata as stale, reports the alias unavailable, and refuses execution until a current live discovery recreates the route

#### Scenario: Authority or authentication context changed
- **WHEN** the canonical workspace, reviewed authority, endpoint, filters, header references, or resolved header values differ from the context that wrote a cache entry
- **THEN** Kuru does not project or route that entry

#### Scenario: Corrupt cache and healthy server
- **WHEN** an alias has malformed, incompatible, hostile, or over-limit cached bytes but its configured server can be discovered live
- **THEN** Kuru ignores the invalid cache, completes bounded live discovery, and replaces it with a valid entry without requiring manual cache repair

### Requirement: MCP static headers use environment references

Kuru SHALL accept bounded HTTP MCP static-header declarations whose configured values are environment-variable names rather than literal header values. Kuru MUST validate header names, environment names, reserved protocol-header exclusions, and resolved values before use; apply the resolved headers to initialize, discovery, tool call, protocol-version, and session-close requests; and keep resolved values out of configuration projections, status, diagnostics, errors, and catalog caches.

#### Scenario: Header applies across one HTTP session
- **WHEN** an enabled HTTP MCP alias resolves a valid static-header environment reference and completes initialization, discovery, one call, and session close
- **THEN** the exact resolved header is present on every request while Kuru continues to own the protocol-managed headers

#### Scenario: Header reference is unusable
- **WHEN** a referenced environment variable is absent, non-Unicode, contains an invalid header value, or names a protocol-managed header
- **THEN** that alias degrades without a request and no diagnostic or persisted record contains the resolved value

### Requirement: MCP catalog status is one bounded projection

Kuru SHALL project each configured alias as exactly one of disabled, live, stale, or degraded together with only its filtered bounded metadata and safe diagnostic. The CLI and shared TUI command registry MUST use this projection; status MUST distinguish cached metadata from current availability.

#### Scenario: Mixed catalog health
- **WHEN** enabled aliases are respectively live, offline with valid cached metadata, and failed without usable metadata while another alias is disabled
- **THEN** one catalog operation reports each state independently and retains tools only from the live and valid stale filtered projections

### Requirement: MCP authorization state remains alias local and non-authoritative

The existing MCP catalog projection SHALL add a bounded authorization state for each OAuth-enabled HTTP alias that distinguishes login required, authorized, refresh/relogin required, native-store unavailable and authorization failure without exposing tokens, client secrets, callback codes or raw remote bodies.

#### Scenario: Resolve the login for a single alias
- **WHEN** Kuru looks up an MCP authorization record
- **THEN** Authorization state MUST NOT make cached metadata live, grant tool permission, start a provider turn, authorize another alias, or hide the existing disabled/live/stale/degraded availability state. Static-header aliases SHALL keep their existing header/session behavior and MUST NOT inherit OAuth credentials.

#### Scenario: Mixed static and OAuth aliases are inspected
- **WHEN** one HTTP alias is live through static headers, another requires OAuth login, a third has stale metadata and an expired credential, and a fourth is disabled
- **THEN** one catalog/status operation reports each availability and authorization state independently without resolving disabled credentials, creating routes from stale metadata, or printing secret material

### Requirement: Retain only confirmed live MCP routes

Kuru SHALL distinguish the last complete listing in a running alias from its private catalog cache. Retaining live tools after a failed refresh MUST require the same active stdio worker or HTTP session, matching workspace and credential context and the exact published routes. This exception MUST NOT turn disk metadata into authority.

#### Scenario: The alias loses its prior session or authority

- **WHEN** a subsequent listing cannot establish a complete new catalog after session loss or a validated credential change
- **THEN** the process MAY display known entries as stale and MUST refuse their calls until a complete live listing succeeds
- **AND** cache reads still reject mismatched authority, and explicit logout or inability to establish authorization cannot revive a prior listing

#### Scenario: Failure after partial progress

- **WHEN** a refresh gets one valid page then a checked listing failure while the preceding live session and routes are intact
- **THEN** exactly the last complete live set stays available and no unverified page is persisted, offered or routed

#### Scenario: Prior names can be shown only for inspection

- **WHEN** the running process can safely display only names after an authority change or after a listing exceeded its retained metadata budget
- **THEN** these names appear only to the person and do not enter provider offers or hook identity selection

### Requirement: Refresh changed MCP offers at inference boundaries

Kuru SHALL refresh a changed MCP alias before the next provider offer using the existing checked listing, permission and route publication path. It MUST preserve unchanged aliases and the exact identity of each in-flight proposal and its associated hooks. A failed refresh follows the same retained-session and stale handling as explicit discovery.

#### Scenario: A tool changes its own server listing

- **WHEN** a tool call reports that its alias changed and returns a confirmed result
- **THEN** Kuru settles that call under its original offer, relists the changed alias before the next provider wave and advertises the resulting permitted tools without contacting unchanged aliases

#### Scenario: A second change races refresh

- **WHEN** a new notification arrives during an outstanding listing operation
- **THEN** it remains pending for the next offer boundary, and no wave waits for an unending series of relistings

### Requirement: Inspect MCP resources and prompts

Discovery SHALL list the tools, resources and prompts an enabled, admitted MCP server advertises, including on a server with no tools. Each listing uses bounded pagination, checked metadata, isolation and the alias's existing transport and cache. Inspection SHALL distinguish server aliases, exact addresses, prompt names and argument descriptions, without fetching any content.

#### Scenario: A server offers only resources and prompts

- **WHEN** such a server connects over stdio or Streamable HTTP
- **THEN** Kuru requests the advertised lists, includes both in catalog inspection and never requests tools or a body

#### Scenario: Unavailable or changing content

- **WHEN** a list changes, fails validation, is unavailable or a prior cache record lacks this contract
- **THEN** Kuru refreshes only affected aliases under existing bounds, treats incompatible cache data as a miss and keeps unavailable metadata separate from live offers
- **AND** one failed alias cannot remove another's listings or revive its own authority through cache data

### Requirement: Offer native MCP resource tools

Kuru SHALL offer resource listing and reading to workspace-capable parts when active catalogs provide resources. Listing SHALL page through checked metadata without fetching bodies or offering denied addresses. A prompt SHALL never become a model-invocable command.

#### Scenario: Fresh and changed offers

- **WHEN** discovery or a server refresh adds or removes the last resource listing
- **THEN** the next eligible provider offer reflects the change once and preserves unrelated tools

#### Scenario: Unavailable content

- **WHEN** content is stale, on a disabled server or outside the current authority
- **THEN** no resource or prompt can be retrieved using that listing

### Requirement: Generate checked stateless MCP headers

The HTTP client SHALL derive protocol, method, name and parameter headers from the admitted stateless request and the exact live tool declaration. A configured header MUST NOT override them. Invalid header annotations MUST omit only the affected tool with a bounded name and reason in the alias diagnostic. Unusable argument values MUST fail before dispatch.

#### Scenario: Nested parameter values

- **WHEN** a tool schema marks an optional nested primitive in a chain of properties
- **THEN** the client extracts the exact argument path, omits absent values and encodes non-ASCII, unsafe or sentinel-shaped values, including request names, with the protocol encoding.

#### Scenario: Invalid declaration among valid tools

- **WHEN** header names collide without regard to case, violate HTTP tokens, describe an unsupported type or annotate a non-static path
- **THEN** the rejected tool has no callable route, a safe diagnostic identifies it, and the other tools remain usable.

#### Scenario: Configuration tries to replace generated values

- **WHEN** a static header declaration occupies a protocol-owned name
- **THEN** it cannot reach an outgoing request.

### Requirement: Recheck expired stateless MCP listings

Kuru SHALL consider a positive stateless list lifetime only until the earliest explicit page expiry. A zero lifetime or an acknowledged list change can make the alias immediately due for a new listing. A lifetime MUST NOT trigger background polling, extend authority or bypass a checked listing.

#### Scenario: Independent page lifetime

- **WHEN** one page has expired and the remaining pages are within their freshness hints
- **THEN** Kuru checks the affected alias at the next eligible offer boundary, without contacting unaffected aliases

#### Scenario: An earlier notification

- **WHEN** a notification arrives before the advertised lifetime expires while earlier tool calls are in flight
- **THEN** those calls settle under their original offers and the next wave sees the checked replacement, with the existing stale behavior on failure
