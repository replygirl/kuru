## ADDED Requirements

### Requirement: Responses tool strictness

Kuru SHALL select strictness per offered function from the Responses schema subset before measuring or dispatching the request. Eligible schemas SHALL be strict. Ineligible schemas SHALL stay non-strict. Kuru SHALL preserve MCP declarations, dispatch constraints, permission evaluation and local argument checks. Kuru SHALL NOT retry a rejected request by downgrading strictness.

#### Scenario: Mixed tool catalog

- **WHEN** a request contains a closed eligible tool and an MCP tool with unsupported schema keywords
- **THEN** repeated builds use identical tool bytes, mark only the eligible tool strict and preserve the MCP schema

#### Scenario: Omitted native argument

- **WHEN** the strict projection makes an optional native argument required and nullable
- **THEN** a null for that argument has the same meaning as omission at hook and permission review and during execution
- **AND** explicit required arguments and server-declared MCP values keep their semantics
