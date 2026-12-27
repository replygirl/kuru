## ADDED Requirements

### Requirement: Check the exit dream recipient

The independent exit dream SHALL recheck the captured provider destination against the actual project and attached store before any provider dispatch. A background process MUST NOT establish an initial destination, grant approval or substitute another provider.

#### Scenario: The approved route remains in place
- **WHEN** the independent worker reacquires the unchanged session and recognizes its destination
- **THEN** the worker can finish consolidation using the captured configuration.

#### Scenario: Missing approval
- **WHEN** the same worker cannot prove destination recognition
- **THEN** it closes its session admission without sending project context.
