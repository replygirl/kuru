# Spec Delta

## ADDED Requirements

### Requirement: Bounded actor tool results

Every tool result and error delivered to a part SHALL use a single byte allowance after credential projection. Cuts MUST report omitted amounts, keep UTF-8 and redaction markers whole and preserve structured status, exit and paging fields. Shortened text SHALL keep its head and tail. Producer safety limits and protocol rejections SHALL remain independent.

#### Scenario: Structured and plain results cross the allowance

- **WHEN** a built-in, cognitive, peer or MCP result exceeds its allowance
- **THEN** the part receives a bounded result with an omission count, complete text boundaries and valid JSON for structured results, and the corresponding hook receives only bounded projected data

#### Scenario: A producer reaches its safety limit

- **WHEN** a file, shell stream or web body reaches its capture limit or an MCP record exceeds its hard limit
- **THEN** Kuru identifies capture loss before any actor cut or rejects the oversized protocol record without offering it for recovery

### Requirement: Private recovery during an open session

A part SHALL be able to read omitted, redacted output of an effectful tool using bounded pages during the current session, subject to bounded retention. Recovery MUST NOT repeat the effect, restore secrets, expose the payload to another part, hooks or the public transcript, or persist the retained data. Evicted and foreign references SHALL be unavailable.

#### Scenario: Read a shell or MCP result

- **WHEN** the calling part follows a retained result reference
- **THEN** the live continuation receives a page of the projected result with a byte cursor, and the private receipt and post-tool hook retain only page metadata

#### Scenario: Session or reader changes

- **WHEN** another part requests a result or the caller switches or closes its session
- **THEN** the result cannot be read from that other part, session or a later reopen
