## ADDED Requirements

### Requirement: Optional answer checking

When explicit Run receives `--output-schema PATH`, it SHALL validate a bounded local schema before configured authority activates and SHALL bind retries to the schema content. The full settled answer determines the verdict independently of delivery format. A schema mismatch MUST NOT uncommit a turn or hide a higher-priority failure.

#### Scenario: Invalid schema input
- **WHEN** a schema is unreadable, oversized, invalid or references an external resource
- **THEN** exit 2 precedes memory activation, tool work and provider contact.

#### Scenario: Bounded correction
- **WHEN** a facing answer fails validation
- **THEN** the same speaker may correct it up to twice within the turn budget, with no replay of tools, before one public answer settles. Only requests that can produce that answer receive schema instructions or an eligible native constraint.

#### Scenario: Delivery and exact retries
- **WHEN** a checked turn settles or an exact retry reads it
- **THEN** a match allows exit 0. Invalid JSON, missing text or a mismatch produces a distinct diagnostic and exit 4 if no other failure takes precedence. Text mode emits only matches. Final JSON and terminal stream records include the separate verdict. Truncation and redaction never affect the check.

#### Scenario: Changed schema
- **WHEN** a caller adds, removes or changes the schema for the same ID
- **THEN** the request exits 2 without dispatch. An identical retry returns the stored response with its verdict without repeating provider or tool work.
