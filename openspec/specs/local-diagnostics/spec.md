# local-diagnostics Specification

## Purpose
Provide a bounded local command for reporting configuration, trust, authentication, current-project memory, and bundled-engine observations without activating project authority, mutating memory, or contacting an inference provider.

## Requirements

### Requirement: Bounded local doctor report

`kuru doctor` MUST report local configuration validity, workspace trust, ChatGPT subscription status, Responses API-key route status, current-project memory status, and embedded-engine asset integrity using stable fixed status codes. Human and JSON output MUST use the same observations and MUST NOT include credentials, account identifiers, configuration values, private paths, or memory content.

#### Scenario: Independent authentication routes
- **WHEN** a user runs the doctor with either authentication route configured
- **THEN** it reports ChatGPT subscription authentication separately from Responses route configuration, without provider requests, refresh, route fallback, or secret disclosure

#### Scenario: Responses environment authority is not approved
- **WHEN** pure configuration parsing identifies a repository-selected Responses environment-variable name that has not passed the applicable workspace-trust review
- **THEN** the doctor may include that literal in its captured trust manifest, but MUST NOT resolve or look up the variable or read its environment value; it reports the route as unverified while still reporting independent fixed ChatGPT account status

#### Scenario: Invalid and unreadable configuration
- **WHEN** configuration parsing finds invalid content or configuration I/O is uncertain
- **THEN** the report distinguishes invalid configuration from an unreadable or uncertain source using fixed redacted reasons

#### Scenario: Embedded payload check
- **WHEN** the doctor checks the bundled engine asset
- **THEN** it reports whether the embedded asset matches its declared bounded integrity metadata and does not claim to attest to the installed executable or package signature

### Requirement: Non-activating project memory inspection

The doctor MUST inspect only the canonical current project. It MUST NOT create a project, open a writable store, elect or start a service, provision or extract an engine, migrate, repair, or acquire lifecycle ownership. It MAY inspect validated structure and attach to an already-published compatible owner through a bounded read-only handle. If no safe existing owner can be inspected, it MUST report the deeper live database health as unverified.

#### Scenario: Fresh project
- **WHEN** no project memory has been activated
- **THEN** the doctor reports memory as absent without creating files, service state, or engine data

#### Scenario: Existing compatible owner
- **WHEN** a compatible memory owner is already published for the current project
- **THEN** the doctor performs only a bounded read-only inspection and releases its inspection handle without affecting owner lifetime

#### Scenario: Cold or uncertain memory
- **WHEN** project structure is valid but no compatible owner is safely inspectable, or ownership/health is uncertain
- **THEN** the doctor reports the relevant bounded structural result and leaves deeper SQL health unverified without provisioning, repair, or an indefinite wait

#### Scenario: Invalid activation
- **WHEN** activation metadata or canonical project structure is invalid
- **THEN** the doctor reports a fixed redacted invalid-state result and leaves all files unchanged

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

### Requirement: Marker-only protection status
The doctor SHALL distinguish unsealed from sealed project memory in its human and JSON output using only checked local metadata. It MUST identify unfinished conversion and avoid claiming content verification from a marker alone. This check SHALL NOT resolve or present a key, start a store or write state.

#### Scenario: Readable metadata
- **WHEN** doctor inspects a protected project without keychain access
- **THEN** the marker remains reportable separately from deeper storage health

#### Scenario: Unfinished conversion
- **WHEN** a stopped conversion still retains the original or awaits predecessor cleanup
- **THEN** the report identifies the incomplete step and does not describe the entire directory as sealed

### Requirement: Explain unused provider connections

When provider sections are present but unused, doctor SHALL report one fixed informational finding and auth SHALL explain how to select a route for inspection. Both commands MUST NOT resolve unused target references or read inactive credential variables. Doctor MUST keep configured names, destinations and values out of diagnostics.

#### Scenario: Inspect a setup with multiple providers

- **WHEN** two routes coexist and only one is selected
- **THEN** a local check reports the selected route's availability under existing authorization rules and explains how to check another
- **AND** unselected connections cause no requests or credential reads.
