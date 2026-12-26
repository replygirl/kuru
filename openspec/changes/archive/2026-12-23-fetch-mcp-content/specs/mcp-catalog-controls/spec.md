## ADDED Requirements

### Requirement: Offer native MCP resource tools

Kuru SHALL offer resource listing and reading to workspace-capable parts when active catalogs provide resources. Listing SHALL page through checked metadata without fetching bodies or offering denied addresses. A prompt SHALL never become a model-invocable command.

#### Scenario: Fresh and changed offers

- **WHEN** discovery or a server refresh adds or removes the last resource listing
- **THEN** the next eligible provider offer reflects the change once and preserves unrelated tools

#### Scenario: Unavailable content

- **WHEN** content is stale, on a disabled server or outside the current authority
- **THEN** no resource or prompt can be retrieved using that listing
