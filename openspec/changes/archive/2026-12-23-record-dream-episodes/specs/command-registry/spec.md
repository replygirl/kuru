## ADDED Requirements

### Requirement: Review and remove an episode through notes

Private notes inspection SHALL distinguish a sourced episode from plain notes and context summaries. The command line SHALL support bounded earlier pages with retained revision and checked identity, mode and scope. The person SHALL be able to forget one episode by its existing note sequence.

#### Scenario: Earlier page after another write

- **WHEN** the person continues a notes page after its project changed
- **THEN** rows refer to the pinned history with the earlier revision identified
- **AND** changing the owner, mode or scope cannot transfer that cursor

#### Scenario: Inspect a separate personal address

- **WHEN** a person selects personal notes with no provider configured
- **THEN** private inspection can page the recorded summaries without opening project history or authorizing a conversation
