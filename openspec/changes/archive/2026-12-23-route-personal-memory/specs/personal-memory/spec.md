## ADDED Requirements

### Requirement: Bound personal actor context

Only an authorized project, actor and verified recipient SHALL receive scoped personal rows. The rows MUST be labelled, bounded and subject to ordinary visibility and context budgets. The runtime MUST withhold personal access when unselected, unapproved or serving third-party ingress without its own authority. Recheck identity, consent and recipient before sending personal material, including replay after a retry delay.

#### Scenario: An authorized person opens another project

- **WHEN** two independently enabled projects use the same personal store and the same declared identity
- **THEN** that actor can recall its personal records in either project, without acquiring the other's private history or conversation.

#### Scenario: A destination or choice changes

- **WHEN** permission is revoked or the recipient changes before a follow-up send or retry
- **THEN** the pending request cannot dispatch personal material under the old authority.

#### Scenario: Ordinary access is off

- **WHEN** a mode declares personal locations but the project has no answer, the person turned it off or a client lacks local authority
- **THEN** the operation reads no personal records, grants no personal writes and does not initialize personal storage.

### Requirement: Explicit personal note writes

A private or shared personal write SHALL name personal scope and check its destination against the current actor grant before a mutation can begin. It MUST preserve originating project, session, writer and mode evidence. Lost replies MUST use the personal store's receipt without replay or inferring success from another store. No dream may bypass candidate publication.

#### Scenario: Wrong scope or principal

- **WHEN** an actor asks to write outside the declared scope or lacks the selected store's writer grant
- **THEN** neither store receives that note.

#### Scenario: A reply is lost

- **WHEN** a personal append has an uncertain result
- **THEN** settle it from the original receipt or report uncertainty without issuing a replacement write.
