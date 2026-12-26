## ADDED Requirements

### Requirement: Route a named Responses invocation

Kuru SHALL take the wire protocol, credential variable, endpoint, model facts and accounting route from the same effective selection. Named routes MUST NOT inherit the existing Responses endpoint, API key variable, another provider's saved model or effort, or subscription credentials. The subscription destination stays fixed. A failed request MUST NOT switch providers implicitly.

#### Scenario: Pick one configured route

- **WHEN** a file, typed assignment or provider flag chooses one of two connections
- **THEN** only the selected endpoint receives its configured key
- **AND** the matching saved choice and route-specific accounting apply without using facts from another service.

#### Scenario: Use a built-in route beside named sections

- **WHEN** a file selects the subscription with separate API connection settings
- **THEN** `--provider responses` uses the effective Responses settings
- **AND** selecting the subscription continues to use only native authentication and its fixed destination.
