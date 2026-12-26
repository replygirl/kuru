## ADDED Requirements

### Requirement: Hosted session lifecycle
The host SHALL let its original client list bounded catalog pages and create, resume, rename, remove, restore, fork and close sessions through ordinary runtime authority. A drive grant alone MUST NOT expose catalog contents or permit these changes. Management SHALL refuse to race active work. Selection SHALL retain the project's existing driver, workspace and settled source checks. A session change MUST begin a fresh private attachment generation and public projection. A different client MUST NOT follow the original into another conversation.

#### Scenario: Manage a saved session
- **WHEN** the original client lists sessions, renames an entry, selects another session, removes the previous entry and restores it
- **THEN** the paged catalog reflects the ordinary lifecycle, the restored entry can be resumed and closing preserves it.

#### Scenario: Change the conversation
- **WHEN** the original client creates, resumes or forks to another session while alone
- **THEN** only the newly selected session can be attached through the new endpoint and the client receives its current public snapshot, without carrying prior events or answers.

#### Scenario: Refused management
- **WHEN** an observer or delegated driver attempts a catalog operation, a turn is active, another client is attached during a switch, or the target is unavailable
- **THEN** the host refuses the operation and keeps the current selection and accepted work intact.
