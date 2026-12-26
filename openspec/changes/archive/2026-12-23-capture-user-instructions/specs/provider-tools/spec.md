## ADDED Requirements

### Requirement: Protect standing user configuration

Built-in file mutation tools SHALL refuse changes in the selected Kuru user configuration directory within the workspace, including resolved aliases and new files. Ordinary write grants and invocation approval MUST NOT override this restriction.

#### Scenario: Generated project settings
- **WHEN** a file tool requests creation or modification inside an overlapping user configuration directory
- **THEN** Kuru rejects the operation before mutation and retains ordinary file access outside the protected directory subject to existing policy.
