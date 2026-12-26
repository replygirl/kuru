## MODIFIED Requirements

### Requirement: Attributed outside delivery

The independently permissioned `remember` tool SHALL hand a bounded message only to the active part or relationship named by the caller in the selected conversation's reviewed mode. The recipient's history, input and exported memory MUST retain the outside origin and the client's declared display name. Client identity MUST NOT confer any permission. The tool MUST leave all notes and unrelated histories unchanged.

#### Scenario: Recipient receives a message

- **WHEN** an authorized client names an active recipient
- **THEN** only that recipient receives the untrusted outside message in the selected conversation and may decide what to keep with its own tools

#### Scenario: Refused delivery

- **WHEN** permission, workspace trust or a valid active recipient is missing
- **THEN** the server discloses no private state and makes no delivery

#### Scenario: A file mode is missing or has changed

- **WHEN** the selected mode, composition or recipient history no longer matches a reviewed and stored definition
- **THEN** new mail is refused before any delivery and a known exact acknowledgement remains recoverable
