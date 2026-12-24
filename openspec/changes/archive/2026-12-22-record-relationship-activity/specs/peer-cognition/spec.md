## ADDED Requirements

### Requirement: Record relationship formation and engagement

The runtime SHALL retain a record of every new relationship formation and explicit or mode-driven engagement under its canonical identity. Each record MUST carry the selected session, any admitted turn and a typed proposer. The record SHALL commit with its corresponding operation. A missing older formation MUST remain unknown.

#### Scenario: A peer forms a relationship and someone selects it later

- **WHEN** a participating peer proposes a relationship during a turn and the user activates it in another session
- **THEN** inspection after reopen identifies the peer and its turn separately from the later user action and its session.

#### Scenario: A mode engages an existing relationship

- **WHEN** a mode selects the relationship at turn completion
- **THEN** the final engagement is recorded with that turn even if the focus immediately expires, without storing private triggering text.

#### Scenario: An older relationship or a failed change

- **WHEN** a preexisting relationship has no formation record or a requested activation did not commit
- **THEN** inspection preserves the gap without inventing past activity.

### Requirement: Human inspection of the peer pool

The runtime SHALL project current membership, role, availability, focus and each last modeled report without instructions or inferred state history. Human inspection SHALL page every retained relationship history and notes row newest first under the selected identity, including inactive relationships. Only authorized note text and text proved public for this relationship and session MAY appear. Omitted private content MUST remain identifiable as such.

#### Scenario: Page a relationship across a later write

- **WHEN** a reader continues a history or notes page after another append
- **THEN** older rows retain their original IDs and session attribution at the first revision, and an unrelated stream or owner cannot reuse the cursor.

#### Scenario: Private work mixed with a public answer

- **WHEN** one relationship retains private inputs, drafts, reasoning, tool records, a public answer and a note
- **THEN** the answer and note are readable without disclosing private bodies, member notes or instructions, generating another prompt or writing memory.
