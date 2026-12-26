## ADDED Requirements

### Requirement: Read checked MCP content as untrusted text

Kuru SHALL authorize an exact configured alias and listed URI or prompt before fetching, bind the read to current authority and validate the response. Only a user path can retrieve a prompt. Both operations SHALL preserve bounded redacted text and alias attribution, never convert server text into instructions or tool grants, and preserve cancellation, transport cleanup and no automatic replay.

#### Scenario: Denied or unattended request

- **WHEN** a selected address or prompt is denied or requires an unavailable foreground choice
- **THEN** Kuru reports a structured refusal without sending a fetch, including before opening a new server for that operation

#### Scenario: Text and identity

- **WHEN** a listed resource or a prompt with its required arguments returns valid text
- **THEN** Kuru projects bounded text with the server alias and original identity, excluding recognized secrets, role changes and unrelated metadata

#### Scenario: Unsafe or interrupted result

- **WHEN** the URI differs, required arguments are absent, the body is unsupported or oversized, or a request is cancelled
- **THEN** no partial body enters the result, no second fetch starts and Kuru retains transport ownership through cleanup
