# worker-transcripts Specification

## Purpose
Keep an inspectable private record of each worker’s work under the originating project and session. Preserve the original brief and the last confirmed outcome without sharing its internal exchanges with parts or session readers.

## Requirements

### Requirement: A project-private record for each worker

The project store SHALL keep each worker's ordered transcript separate from its originating part and public conversation. A checked record MUST identify the session, turn, originating part, worker and optional immediate parent. Appends MUST use the existing writable main view, private message codec and bounded checkpoint rules. A missing final outcome MUST remain visibly unfinished.

#### Scenario: Record work and settle

- **WHEN** an admitted worker starts and later returns, fails, is limited or is interrupted
- **THEN** its checked messages and outcome are committed together at each checkpoint
- **AND** a duplicate start or an append after settlement cannot replace its recorded evidence

#### Scenario: Invalid identity or payload

- **WHEN** a caller supplies a foreign scope, malformed identity or oversized entry
- **THEN** no message or status is written for that checkpoint

### Requirement: Selected and bounded inspection

Owner inspection SHALL list workers for the chosen project and session and read only the selected transcript, with explicit revision and paging bounds. Normal session forks, exports, searches and actor history MUST exclude worker records. Session removal MUST retain the original private record. Explicit project purge MUST remove it with the store.

#### Scenario: Inspect during further work

- **WHEN** the original transcript advances after a read starts
- **THEN** the reader returns data at the selected revision or a visible stale-read error
- **AND** cannot reuse a cursor to select a sibling or another session

#### Scenario: Retained private ownership

- **WHEN** a session with delegated work is forked, exported and removed
- **THEN** the private work remains available to an owner selecting the original session
- **AND** it appears in neither the forked session nor the public export

#### Scenario: Explicit deletion

- **WHEN** the owner purges the project and opens a fresh store
- **THEN** the old workers and their transcripts are absent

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
