## ADDED Requirements

### Requirement: Private worker review

The person using Kuru MUST be able to open a worker in the current session with `/workers`, including after reopening that session. A selection SHALL show the initiating part, immediate parent if present, brief, ordered exchanges and confirmed outcome or explicit uncertainty. Traversal MUST stay within the captured session and revision. Private material SHALL stay out of the public conversation and composer.

#### Scenario: A worker and its child

- **WHEN** the person reopens the session, opens the worker list and selects a child
- **THEN** the panel shows that child's private work with its part and parent, without copying another worker's exchanges
- **AND** closing it leaves no private text in public messages, input history or a subsequent provider request

#### Scenario: More pages and changing data

- **WHEN** the person advances through a list during concurrent work
- **THEN** the next page retains the original selection or reports a read failure
- **AND** closing or replacing the inspection releases the retained view
- **AND** a stale selection cannot switch to another session or fall back to a different record

### Requirement: Deliberate private export

The owner SHALL be able to list worker identities for a selected session, even following reversible removal. Private export MUST require an explicit worker and new output path, publish only that worker's checked transcript and preserve existing files. Ordinary session export and forks SHALL continue to exclude private worker records.

#### Scenario: Export one worker

- **WHEN** the owner lists a removed session's workers and exports a listed identity
- **THEN** the list returns metadata only and the new private file contains the selected work and originating session at the captured revision
- **AND** the transcript is absent from command output, ordinary session export and a fork

#### Scenario: Wrong selection or occupied output

- **WHEN** a worker is absent from the selected project and session, a checked read fails or an output already exists
- **THEN** the operation reports failure, publishes no partial transcript and preserves the existing file
