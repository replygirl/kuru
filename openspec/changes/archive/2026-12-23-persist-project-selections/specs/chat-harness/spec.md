## ADDED Requirements

### Requirement: Persist a single choice at the workspace root

The shell command `kuru config set` SHALL write a mode, model or effort to the exact workspace's project-local file by default or the project file on explicit request. It MUST check the requested choice and merged configuration against managed policy and mode constraints before publication. It MUST preserve unrelated bytes, including comments and other layers' absence, and accept unfamiliar provider choice names. It SHALL report the file and any higher layer, including the possibility of a remembered choice when writing the project layer.

#### Scenario: Save without activating authority

- **WHEN** the user saves a model on a project with configured tools and an existing approval
- **THEN** the command changes only the requested setting, preserves the approval, and opens no memory, provider or tool.

#### Scenario: Refuse unsafe publication

- **WHEN** a target is tracked project-local configuration, unsafe, oversized or concurrently changed, or the value conflicts with management or a mode invariant
- **THEN** the command refuses before publishing and preserves existing bytes. A failure after replacement reports uncertain publication separately.

#### Scenario: New private choice

- **WHEN** a new project-local file is not already ignored by Git
- **THEN** Kuru adds a path-specific private exclude rule for that worktree or reports the failure while keeping the file. Tracked ignore files and global settings remain untouched.
