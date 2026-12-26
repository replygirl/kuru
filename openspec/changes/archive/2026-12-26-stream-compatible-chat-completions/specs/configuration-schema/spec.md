## ADDED Requirements

### Requirement: Select a Chat Completions connection

A named provider SHALL accept the `chat-completions` protocol with its own required HTTP(S) endpoint and optional API-key environment name. Native validation and the schema SHALL agree on field shapes. The built-in Responses connection MUST retain its fixed protocol. A connection without a key setting MUST send no authorization header.

#### Scenario: Local service beside an authenticated service
- **WHEN** a configuration contains a local connection, a keyed connection and legacy Responses credentials
- **THEN** selecting the local connection sends no key and does not resolve either other credential
- **AND** the keyed connection uses only its configured variable and refuses missing or unusable key material before dispatch

#### Scenario: Validate after layering
- **WHEN** personal and workspace layers supply different fields of one Chat Completions connection
- **THEN** the selected connection respects all ordinary typed overrides, managed constraints and validation of dormant literals
- **AND** no connection can change the built-in Responses protocol or silently use an endpoint borrowed from another section
