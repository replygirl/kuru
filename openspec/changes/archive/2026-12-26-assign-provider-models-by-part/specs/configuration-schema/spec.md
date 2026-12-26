## MODIFIED Requirements

### Requirement: Layer named provider connections

Kuru SHALL accept up to 64 named provider sections, applying the existing configuration order and retaining the source of each effective field. A named Responses connection MUST supply its protocol, endpoint and one credential setting after layering. The parser and published schema SHALL enforce the same supported section shapes. Top-level provider, model and effort remain the project defaults.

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

#### Scenario: Configure an API key pool

- **WHEN** a provider section selects `api_key_pool`
- **THEN** it MUST supply two or three distinct environment variable names in order, with no simultaneous explicit `api_key_env`, including the legacy Responses spelling
- **AND** an empty, duplicated, interpolated, malformed or oversized pool or a subscription pool fails before activation, even in an unselected section

#### Scenario: Layer a key choice

- **WHEN** two sources supply a pool for the same provider
- **THEN** the higher-precedence list replaces the earlier list as a unit and existing managed locks continue to apply
- **AND** a section with neither choice retains the same required or optional key behavior as before

## ADDED Requirements

### Requirement: Configure one provider and model per participant

Kuru SHALL accept bounded `part_models` entries by mode and selector. Each selection names a configured provider, model and optional effort. A mode MAY still supply only its existing Codex model and effort. A person's settings, including older remembered Codex choices, SHALL retain their ordinary layers and remain subject to applicable managed constraints.

#### Scenario: Separate two conflicting choices
- **WHEN** a user file, a saved Codex choice and a later explicit file match the same active actor on a Codex session
- **THEN** the explicit file wins and its removal exposes the saved pair, with the ordinary file taking effect after clear
- **AND** within one layer the exact stable ID takes priority over a unique active name and a complete provider selection takes priority for an identical selector

#### Scenario: Resolve after a membership change
- **WHEN** a mode changes or a dream adds, retires or restores a part
- **THEN** stable selectors stay with the original ID, names follow the unambiguous active holder and inactive selectors are reported without routing calls
- **AND** a relationship uses its own ID and otherwise follows the same inherited choices as an unassigned part

#### Scenario: Reject a malformed selection
- **WHEN** a choice has an unknown provider, a missing model, an unsupported shape or an applicable managed conflict
- **THEN** Kuru rejects it before dispatch and preserves existing remembered choices
