## ADDED Requirements

### Requirement: Local inspection and stopping of session jobs

The originating interactive terminal SHALL let the person list, read and stop session jobs even when the mode withholds peer access. Operations MUST use only the current session's handles, display bounded redacted text as data and preserve any in-flight turn. They SHALL NOT send command output to a model or grant any part permission.

#### Scenario: Person stops a job

- **WHEN** the person lists jobs, inspects a running handle and requests a stop
- **THEN** the terminal shows its status and new safe output, then confirms stopped or reports unresolved cleanup
- **AND** a later session cannot operate that handle
