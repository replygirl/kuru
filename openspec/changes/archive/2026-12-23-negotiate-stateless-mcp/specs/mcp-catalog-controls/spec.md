## ADDED Requirements

### Requirement: Generate checked stateless MCP headers

The HTTP client SHALL derive protocol, method, name and parameter headers from the admitted stateless request and the exact live tool declaration. A configured header MUST NOT override them. Invalid header annotations MUST omit only the affected tool with a bounded name and reason in the alias diagnostic. Unusable argument values MUST fail before dispatch.

#### Scenario: Nested parameter values

- **WHEN** a tool schema marks an optional nested primitive in a chain of properties
- **THEN** the client extracts the exact argument path, omits absent values and encodes non-ASCII, unsafe or sentinel-shaped values, including request names, with the protocol encoding.

#### Scenario: Invalid declaration among valid tools

- **WHEN** header names collide without regard to case, violate HTTP tokens, describe an unsupported type or annotate a non-static path
- **THEN** the rejected tool has no callable route, a safe diagnostic identifies it, and the other tools remain usable.

#### Scenario: Configuration tries to replace generated values

- **WHEN** a static header declaration occupies a protocol-owned name
- **THEN** it cannot reach an outgoing request.
