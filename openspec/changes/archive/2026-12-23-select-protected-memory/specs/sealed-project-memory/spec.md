## ADDED Requirements

### Requirement: Terminal sealing and recovery
Kuru SHALL warn before explicitly sealing an existing project and require an affirmative conversion choice. The first seal in a data directory SHALL also require a person to receive and acknowledge the recovery key outside conversation. Recovery MUST use explicit hidden input. Recovery material MUST NOT enter command arguments, saved prompts, activity diagnostics or ordinary output.

#### Scenario: First use
- **WHEN** a person chooses sealing and the directory has no confirmed key
- **THEN** Kuru explains that losing both copies loses access, displays the key at a terminal and waits for a separate acknowledgement before sealing

#### Scenario: Unattended first seal
- **WHEN** an unattended command would seal the first project in the data directory
- **THEN** the command stops with guidance, even with the conversion confirmation flag, and no project is created or converted

#### Scenario: Explicit existing project
- **WHEN** a person invokes `kuru memory seal`
- **THEN** Kuru names the plaintext predecessor removed after validation and publication, prior backups, exports and preserved SQLite input before accepting a conversion

#### Scenario: Hidden recovery
- **WHEN** a user supplies the recovery option for a supported project or backup operation
- **THEN** the terminal obtains the key without echo and hands it to the project memory boundary alone
