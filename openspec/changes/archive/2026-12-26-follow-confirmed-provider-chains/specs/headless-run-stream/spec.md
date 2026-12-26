## ADDED Requirements

### Requirement: Report unattended provider fallback

Headless runs SHALL expose actor moves through the existing event and diagnostic projections, with actual per-route usage available to cost inspection. They MUST NOT grant destination authority. A missing project decision SHALL use the structured destination refusal.

#### Scenario: An unapproved alternative
- **WHEN** a headless run needs to move to a new provider
- **THEN** it stops with status 3 and a redacted structured refusal before contacting that provider

#### Scenario: Account for an approved move
- **WHEN** a confirmed service answers after the previous entry's eligible rejection
- **THEN** recorded usage identifies the failed service and the answering service
- **AND** visible movement notices contain no credentials, private endpoints or remote error bodies
