# Spec Delta

## ADDED Requirements

### Requirement: Independently authorized Messages routes

Kuru SHALL support the Anthropic Messages protocol behind the provider boundary. The built-in `anthropic` route SHALL use its own service endpoint and `ANTHROPIC_API_KEY` by default. A named Messages section MUST supply its own endpoint and key variable. No route may reuse another route's key or login implicitly.

#### Scenario: Configure two services

- **WHEN** the built-in route and a named Messages section both have complete settings
- **THEN** each selection sends only its own environment key in the service key header and a fixed version header to its reviewed destination
- **AND** changing the protocol of the built-in route fails with the section named

#### Scenario: Repository requests a destination

- **WHEN** a repository selects a Messages route or changes its credential source or destination
- **THEN** discovery and inference wait for the applicable workspace review
- **AND** offline diagnosis reports key availability without displaying a secret, contacting a provider or granting the key to a tool

### Requirement: Stream Messages through the existing actor contract

Kuru SHALL translate selected tools and ordered content into bounded Messages requests. It MUST mark the shared instruction prefix when present and the growing input for caching on every request. Strict inputs MUST be limited to schemas accepted by this adapter. Responses SHALL use the existing event, attempt and cancellation contracts.

#### Scenario: Two tools finish in one round

- **WHEN** streamed content carries a summary, signed reasoning and two calls with fragmented inputs
- **THEN** only the producing part receives the private summary and both results return together in the next request
- **AND** signed state is confined to the matching continuation in memory and absent from logs, persisted data, public output and other actors' requests

#### Scenario: The next round gains instructions

- **WHEN** workspace instructions change during a tool round
- **THEN** the new instructions apply and any incompatible private continuation is discarded
- **AND** the tool calls and results remain valid on the same provider

#### Scenario: An operation cannot continue

- **WHEN** a request encounters rejection, refusal, truncation, cancellation or an incomplete stream
- **THEN** Kuru reports a bounded local outcome without exposing a remote body
- **AND** only an eligible explicit rejection before acceptance can retry within the existing budget
