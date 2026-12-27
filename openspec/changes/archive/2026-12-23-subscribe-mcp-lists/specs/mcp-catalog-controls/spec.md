## ADDED Requirements

### Requirement: Recheck expired stateless MCP listings

Kuru SHALL consider a positive stateless list lifetime only until the earliest explicit page expiry. A zero lifetime or an acknowledged list change can make the alias immediately due for a new listing. A lifetime MUST NOT trigger background polling, extend authority or bypass a checked listing.

#### Scenario: Independent page lifetime

- **WHEN** one page has expired and the remaining pages are within their freshness hints
- **THEN** Kuru checks the affected alias at the next eligible offer boundary, without contacting unaffected aliases

#### Scenario: An earlier notification

- **WHEN** a notification arrives before the advertised lifetime expires while earlier tool calls are in flight
- **THEN** those calls settle under their original offers and the next wave sees the checked replacement, with the existing stale behavior on failure
