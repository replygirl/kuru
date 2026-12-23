# Spec Delta

## ADDED Requirements

### Requirement: MCP metadata client document path

Both native configuration and the published schema SHALL require a non-root HTTPS path for an MCP Client ID Metadata Document, subject to the existing 2048-byte OAuth client ID limit.

#### Scenario: Metadata URL lacks a document path
- **WHEN** a metadata identity specifies only a host, root path or query
- **THEN** the native parser and published schema reject the identity before authentication

### Requirement: MCP event cursor header ownership

The native parser and published schema SHALL reserve `Last-Event-ID` for the connector's request-scoped event cursor.

#### Scenario: Configured cursor header
- **WHEN** an alias maps any casing of this header to a static environment value
- **THEN** both validation paths reject it before a request is sent
