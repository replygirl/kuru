## ADDED Requirements

### Requirement: Layer named provider connections

Kuru SHALL accept up to 64 named provider sections, applying the existing configuration order and retaining the source of each effective field. A named Responses connection MUST supply its protocol, endpoint and credential environment name after layering. The parser and published schema SHALL enforce the same supported section shapes. Provider, model and effort remain top-level choices.

#### Scenario: Combine two layers

- **WHEN** a user supplies one connection field and another layer supplies the rest
- **THEN** the selected route uses its own completed section and keeps each field's source
- **AND** typed overrides and dedicated flags follow their ordinary precedence.

#### Scenario: Preserve the existing Responses settings

- **WHEN** a layer uses top-level `api_base` or `api_key_env`
- **THEN** these are the same settings as their counterparts under `providers.responses`
- **AND** duplicate spellings in a single layer fail naming both places, while managed locks apply across both spellings.

#### Scenario: Check every section

- **WHEN** even an unselected section has an unknown key, invalid literal, forbidden field or malformed reference
- **THEN** loading fails with the affected setting identified and no credential value exposed
- **AND** Kuru rejects sections for `codex` and `demo`, any attempt to change the Responses protocol, and an undefined selection.

#### Scenario: Review the effective values

- **WHEN** a person inspects effective configuration from the CLI or terminal
- **THEN** the values and source information remain available under the existing inspection contracts
- **AND** credentials and secret query values are redacted in every URL, including those of inactive connections.

#### Scenario: Save a choice beside several connections

- **WHEN** a person saves a mode, model or effort while connections are inactive or their references are unset
- **THEN** the choice is checked against every managed lock without reading a reference
- **AND** the edit leaves the connection settings unchanged.
