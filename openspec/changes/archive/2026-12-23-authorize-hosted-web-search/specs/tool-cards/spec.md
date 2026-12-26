## ADDED Requirements

### Requirement: Inspect sources for a search

A visible `web_search` tool card SHALL distinguish the query, returned source addresses and any omitted results or failure. Kuru MUST treat the response as untrusted data and preserve the existing visibility checks on private calls.

#### Scenario: Inspect a search

- **WHEN** a person expands a settled search
- **THEN** checked sources within the display budget are identifiable without fetching a page or exposing private part text
- **AND** terminal control characters from a source cannot change the display
