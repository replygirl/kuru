# Spec Delta

## ADDED Requirements

### Requirement: Stable logical message identities

Every stored message SHALL have one identity combining its retained project history, logical namespace and signed sequence. The privileged memory API MUST check the namespace provided by the caller and any session constraint independently of the requested identity. A lookup returns the exact typed row with its recorded attribution or definite absence in that scope. Physical layout names MUST stay outside movable identities.

#### Scenario: Move and reopen

- **WHEN** a part or relationship history or its notes move to a new layout, the project reopens or a checked backup is restored
- **THEN** each retained row still has the original identity.
- **AND** legacy rows keep their original signed sequence, exact text and nullable session evidence.

#### Scenario: Refuse another scope

- **WHEN** a caller presents a foreign namespace or project, or requests a row outside the authorized session
- **THEN** no message content is returned, even for a valid sequence in that other scope.
- **AND** a missing lookup cannot choose a neighboring row.

#### Scenario: Forgotten sequence

- **WHEN** the newest note is forgotten and the store is reopened before appending another
- **THEN** lookup of the old identity in current memory returns definite absence and the new note has a different identity.

### Requirement: Pinned message pages and earlier revisions

Direct, attached and read-only inspection SHALL support older and newer traversal from either end or an exact named row. Each page MUST bound row count and serialized bytes, identify the selected view and revision, report whether that view has advanced and provide a continuation exactly when further rows remain. Continuation MUST stay at the captured commit. An explicit earlier revision MUST be labelled historical.

#### Scenario: Live changes between pages

- **WHEN** another session appends, forgets or promotes a candidate with an earlier sequence
- **THEN** continued traversal returns each row from the captured revision once in the requested order and signals the live change.
- **AND** a new traversal sees the new revision.

#### Scenario: Scoped continuation

- **WHEN** a cursor belongs to another store instance, project, view, namespace, session or direction, names an unreachable revision or lacks its exact anchor
- **THEN** a typed refusal identifies the failed continuation without returning any message content.
- **AND** starting at an absent named message or encountering an oversized first row fails explicitly.

#### Scenario: Earlier inspection

- **WHEN** the user explicitly reads a revision before a forget or layout move
- **THEN** the authorized lookup uses that revision's layout, schema and message content with historical provenance.
- **AND** the historical material does not enter actor context or live history through that read.
