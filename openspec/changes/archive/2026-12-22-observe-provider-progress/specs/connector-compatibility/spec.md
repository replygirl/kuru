## MODIFIED Requirements

### Requirement: Explicit bounded ChatGPT subscription canary

Kuru SHALL provide an operator-invoked `kuru canary --model MODEL` for the fixed ChatGPT subscription route. It MUST use only native Kuru credentials, one bounded no-tool prompt and the ordinary connector progress checks. It MUST NOT activate workspace tools, open or mutate project memory, fall back to the API-key route or become a prerequisite for login, inference, CI or release.

#### Scenario: Report the observation
- **WHEN** a canary report is requested
- **THEN** its versioned sanitized JSON identifies the stages observed and reports verified (exit 0), incompatible (3) or unverified (2). CLI misuse still exits 1. An unrun or inconclusive check, including network, credential, account or provider trouble, remains unverified.

#### Scenario: Slow compatible provider
- **WHEN** the catalog and response keep advancing beyond ninety seconds
- **THEN** the canary uses the completed evidence without a separate total time limit

#### Scenario: Successful limited observation
- **WHEN** an explicit canary receives a valid catalog and completed compatible no-tool response
- **THEN** it reports verified for observed stages and identifies unobserved usage, refresh, tool-call, and reasoning stages instead of claiming they were proved.

#### Scenario: Incompatible or inconclusive account observation
- **WHEN** an explicit canary sees a positively incompatible completed response, or lacks usable Kuru authentication/network access
- **THEN** it emits only fixed sanitized report fields, reports incompatible with exit 3 or unverified with exit 2, and does not read another harness's credentials or alter ordinary route availability.
