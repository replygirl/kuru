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
