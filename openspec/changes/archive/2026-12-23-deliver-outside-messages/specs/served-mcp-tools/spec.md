## ADDED Requirements

### Requirement: Attributed outside delivery

The independently permissioned `remember` tool SHALL hand a bounded message only to the active part or relationship named by the caller. The recipient's history, input and exported memory MUST retain the outside origin and the client's declared display name. Client identity MUST NOT confer any permission. The tool MUST leave all notes and unrelated histories unchanged.

#### Scenario: Recipient receives a message

- **WHEN** an authorized client names an active recipient
- **THEN** only that recipient receives the untrusted outside message in the selected conversation and may decide what to keep with its own tools

#### Scenario: Refused delivery

- **WHEN** permission, workspace trust or a valid active recipient is missing
- **THEN** the server discloses no private state and makes no delivery

### Requirement: Recoverable delivery acknowledgement

A delivery and its journal evidence MUST commit together. The public result SHALL confirm only a known delivery and identify the conversation. An unresolved result MUST NOT be treated as successful. Reusing a delivery identifier within its conversation SHALL require the exact original request and MUST NOT append a duplicate.

#### Scenario: Reply lost

- **WHEN** the client retries a committed delivery with the original identifier, client label, recipient and text
- **THEN** the client can recover its acknowledgement and the recipient still has one copy

#### Scenario: Identifier reused with different contents

- **WHEN** a different request uses an already committed delivery identifier in the same conversation
- **THEN** the request is refused without altering or disclosing the original
