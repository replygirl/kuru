## ADDED Requirements

### Requirement: Scope of memory protection
The CLI, memory, privacy and threat-model references SHALL explain opt-in sealing, recovery, backup handling and the exact storage boundary. They MUST distinguish protected project content from readable metadata, retained plaintext copies and separate state. They SHALL avoid guarantees of secure erasure or protection against processes running as the same user.

#### Scenario: Backup transfer
- **WHEN** a person moves a sealed backup to a different machine
- **THEN** the documentation identifies the recovery key they need, how to provide it and how remapping affects the project and key identity
