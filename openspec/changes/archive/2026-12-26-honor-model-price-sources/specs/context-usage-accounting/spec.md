## ADDED Requirements

### Requirement: Distinguish advertised and assumed prices

Each invocation SHALL retain its actual provider name, model and any applied price schedule with its basis. Session and actor totals SHALL keep provider-advertised and configured estimates separate from API-standard and API-equivalent estimates. A missing rate SHALL remain unknown. Historical records SHALL retain the prices and source labels captured at dispatch.

#### Scenario: Rates change between turns
- **WHEN** a session resumes with changed or removed provider assumptions
- **THEN** estimates for earlier invocations still use the stored schedule and show its original source
- **AND** older records containing only verified API rates remain readable

#### Scenario: Mixed session uses several sources
- **WHEN** the terminal shows costs for a session containing assumed, advertised and unpriced requests
- **THEN** the source labels remain distinct in the session and part views and the missing price is disclosed
- **AND** the standing cost indicator cannot present one source as the whole cost
