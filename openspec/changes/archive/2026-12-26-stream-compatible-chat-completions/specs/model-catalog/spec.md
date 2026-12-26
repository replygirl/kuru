## ADDED Requirements

### Requirement: Distinguish Chat Completions model facts

Kuru SHALL use the Chat Completions connection's own model listing when available. Selection by exact ID MUST remain possible without discovery. Enrichment, accounting and local sizing MUST preserve the route boundary. Matching a Responses, subscription or demo model name SHALL NOT confer prices, tokenization, effort, window or strict schema support.

#### Scenario: Operate without discovery
- **WHEN** the selected endpoint lacks a listing and a model is explicitly configured
- **THEN** Kuru can issue its turn using only the available matching facts and labelled context assumptions
- **AND** an unresolved price or usage component remains unknown

#### Scenario: Discover an unfamiliar model
- **WHEN** the server advertises model facts alongside an unfamiliar ID or effort
- **THEN** valid facts apply before matching pinned facts or local declarations and unknown names remain available
- **AND** only an explicit positive strict-tool capability for the exact model enables that wire option
