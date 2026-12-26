# package-sources Specification

## Purpose

Retrieve a public package archive on explicit request. Keep the source identity and bytes intact for review, without using provider credentials, workspace settings or an external client.

## Requirements

### Requirement: Bounded public package transfer

The connector SHALL resolve only an explicitly requested credential-free direct HTTPS archive or public GitHub coordinate pinned to a full commit, using a checked public address and an independent client.

#### Scenario: A pinned repository
- **WHEN** a caller supplies a public repository with a 40-digit hexadecimal revision
- **THEN** the archive request SHALL name that exact revision and the caller SHALL retain the expected revision for verification
- **AND** a branch name, tag, abbreviated object ID or unsafe component SHALL fail before any network operation

#### Scenario: Restricted destination
- **WHEN** a source contains credentials, query parameters, a fragment, an unsupported scheme or a non-public destination
- **THEN** no archive request SHALL reach that destination

#### Scenario: Reading an archive
- **WHEN** the server supplies a complete identity-encoded success within the byte limit
- **THEN** the caller SHALL receive the original bytes without text conversion or tool-output projection
- **AND** a redirect, partial response, error status, unsupported encoding, stalled transfer or overrun SHALL return no archive
