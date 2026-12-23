## MODIFIED Requirements

### Requirement: Stable diagnostic exit and output contract

The doctor MUST select behavior from the typed CLI command and provide human or JSON reports. Exit `0` means no actionable issue, `1` means invocation paths could not be resolved, `2` means a check is unverified, and `3` means an actionable issue was found. Unselected routes and absent fresh memory are informational.

#### Scenario: Machine-readable report
- **WHEN** a user requests JSON output
- **THEN** the output contains the same fixed observations as human output and contains no secret values, account identifiers, private file paths, or memory rows

#### Scenario: Selected and unused authentication routes
- **WHEN** the selected route lacks its required local sign-in or key, or an authentication route is unused
- **THEN** the selected-route problem returns exit `3` with a fixed remedy, while the unused route is reported as not selected without prompting a route switch

#### Scenario: Fresh project memory
- **WHEN** a project has no activated memory store and its selected authentication route has no actionable issue
- **THEN** memory is reported as not initialized and the command returns exit `0` without creating state

#### Scenario: Untrusted repository
- **WHEN** repository configuration has not received required workspace approval
- **THEN** the doctor may parse the configuration and inspect the captured trust manifest, but reports the trust limitation without looking up that configured name in the environment or reading its value

### Requirement: Doctor does not activate project authority

The doctor MUST NOT execute configured tools or instructions, refresh credentials, perform inference, grant workspace authority or modify local state. Provider and release checks MUST require an explicit `--online` request.

#### Scenario: Local-only observation
- **WHEN** the doctor runs in either report format without the online option
- **THEN** it performs only the existing local checks and makes no provider or release request.

## ADDED Requirements

### Requirement: Opt-in read-only online diagnostics

An online doctor SHALL independently check the selected authorized provider with at most one authenticated model listing and compare the host release manifest with the installed version. Both output formats MUST use fixed redacted findings. Requests MUST stop on completion, cancellation, failure or lost progress, with no whole-operation deadline.

#### Scenario: Selected authorized route
- **WHEN** the selected ChatGPT or Responses route has usable credentials and applicable approval
- **THEN** a valid listing verifies reachability, a credential rejection is actionable, and a malformed catalog or unreachable endpoint is distinguished without echoing remote text or trying another route.

#### Scenario: Missing permission or stale grant
- **WHEN** repository-selected Responses authority lacks approval or a stored subscription needs refresh
- **THEN** the provider check remains unverified without dispatch, reading an unapproved variable or changing any credentials.

#### Scenario: Host update
- **WHEN** the host archive is newer, already current, unavailable or unrecognizable
- **THEN** the report distinguishes those outcomes with only validated versions and appropriate command advice, without installing, writing notice state, or failing solely because an update is available.
