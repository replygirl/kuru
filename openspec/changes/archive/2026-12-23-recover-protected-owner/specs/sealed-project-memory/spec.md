## ADDED Requirements

### Requirement: Managed project recovery
The project owner SHALL admit a supplied recovery key only for an existing, matching sealed identity, including on a machine without the directory marker or native credential. Existing plaintext stores MUST open without native credential access when sealing is selected for new stores. First creation under that setting SHALL require a verified key and a completed first-use handoff.

#### Scenario: Cold recovery
- **WHEN** a starter supplies the directory recovery key for an existing protected project on a fresh machine
- **THEN** the owner can read the project using that key without a native credential, directory enrollment or a replacement project

#### Scenario: A live owner exists
- **WHEN** the supplied key is invalid, the store was replaced or the selected project is plaintext
- **THEN** the caller cannot claim successful recovery by attaching to that owner, and other clients continue normally

#### Scenario: Unattended first creation
- **WHEN** a new project requires sealing but no interactive handoff has completed in this data directory
- **THEN** the owner refuses creation and reports that an interactive first use is required
