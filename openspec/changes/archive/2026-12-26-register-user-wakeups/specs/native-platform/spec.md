# Spec Delta

## ADDED Requirements

### Requirement: Register a periodic wake-up for one user

The platform MUST register and remove a uniquely named periodic wake-up with the current user's native scheduler. It MUST use literal arguments to an absolute executable, reject unsupported systems or unavailable schedulers and restrict cleanup to its own registration and checked files.

#### Scenario: A user requests a wake-up

- **WHEN** a client supplies an opaque key and a checked executable and arguments
- **THEN** the platform requests a per-user launch from launchd on macOS, a systemd user timer on Linux or Task Scheduler on Windows
- **AND** spaces and scheduler metacharacters in supported arguments preserve their literal meaning

#### Scenario: Registration is unavailable

- **WHEN** an argument cannot be represented, a control location is unsafe or the scheduler refuses registration
- **THEN** the client receives a failure and never needs to leave a fallback service waiting
- **AND** the platform attempts cleanup of this invocation's own staged files and job

#### Scenario: The owner disables a registration

- **WHEN** the owner removes a wake-up
- **THEN** future invocations of that job stop and unrelated jobs and files are left alone
