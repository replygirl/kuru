# gateway-administration Specification

## Purpose
Define how the local operator stores and rotates installation credentials, pairs accounts to checked workspaces, manages group access and reviews the audience before redirecting a conversation.

## Requirements

### Requirement: Local messaging credentials

Kuru MUST accept an installed gateway credential only through an explicit local operation. It SHALL isolate the selected channel and data root, use only its checked native gateway service, and keep the supplied secret out of commands, project configuration, record files and diagnostics.

#### Scenario: Initial setup, rotation and removal

- **WHEN** a person provides bounded credentials on standard input for the selected channel
- **THEN** save them to the checked native service for that data root only
- **AND** use the observed record generation for replacement and removal without altering other services.

#### Scenario: Invalid input or unavailable native service

- **WHEN** the input is malformed, the store cannot be used noninteractively or publication is uncertain
- **THEN** report a local failure that contains no token or raw native response
- **AND** never write credentials into the filesystem as a fallback.

### Requirement: Locally managed messaging access

Kuru MUST support explicit local pairing to one project, group activation, access inspection and revocation. Ownership and permission-answering are separate opt-in choices. Only the person operating Kuru may redirect a conversation to an existing, active session in that workspace after viewing the audience and destination.

#### Scenario: Account and group decisions

- **WHEN** a local user redeems a current invitation in the selected directory
- **THEN** bind that platform account to the exact project with only the selected privileges
- **AND** keep group access closed until a separate, explicit activation for that installation and room.

#### Scenario: Offline inspection and revocation

- **WHEN** a person lists or revokes access with a broken or untrusted workspace configuration
- **THEN** do so without loading project authority, exposing credentials or contacting a provider
- **AND** make the updated record visible on reopening and reject stale or corrupt records.

#### Scenario: Missing delivery history for an active account

- **WHEN** an existing pairing has lost its delivery receipt file or the file cannot be read
- **THEN** make the failure visible and refuse any new pairing until delivery history is safe
- **AND** continue to honor local revocation without erasing or repairing a damaged file.

#### Scenario: Change the session audience

- **WHEN** a local operator selects an active session to share with a disclosed conversation
- **THEN** show the account, individual or group audience, checked workspace and session before requiring explicit confirmation
- **AND** refuse a noninteractive, cancelled, stale, unavailable, wrong-workspace or conflicting destination without changing the binding.
