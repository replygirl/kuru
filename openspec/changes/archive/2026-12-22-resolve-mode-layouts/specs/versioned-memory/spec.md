# Spec Delta

## MODIFIED Requirements

### Requirement: Memory inspection

Kuru SHALL expose project memory status and revision history, and provider-free selected-mode notes for one resolved part or relationship identity. Each current note row MUST retain its stored signed sequence and role. Explicit selected-note forget MUST resolve the same identity and exact active notes location and remove only that row by namespace and sequence through an atomic versioned mutation.

#### Scenario: Selected current note is forgotten
- **WHEN** a user requests an existing selected identity's stored note sequence
- **THEN** the active notes location omits only that row after one committed mutation and the result discloses retained history

#### Scenario: Unknown or non-note sequence is rejected
- **WHEN** a user requests a missing sequence or an identity whose current notes namespace does not contain it
- **THEN** Kuru reports the exact request failure without deleting a transcript, another identity's note, or any other current note

#### Scenario: Revision inspection
- **WHEN** the user requests memory history after a committed update
- **THEN** the command reports the durable revision without exposing credentials or unrelated projects.

#### Scenario: Preserve history and disclose scope

- **WHEN** an explicit forget is requested
- **THEN** Kuru refuses an absent store before legacy import or state creation, preserves unrelated notes, conversations, identities and prior Dolt revisions, and discloses that forgetting does not erase historical revisions or other related text.
- **AND** Kuru SHALL document managed runtime configuration, migration, offline use and stopped-store backup and recovery.
