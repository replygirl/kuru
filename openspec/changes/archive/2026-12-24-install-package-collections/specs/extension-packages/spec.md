## ADDED Requirements

### Requirement: Packages from bounded explicit sources

Kuru SHALL accept a directory, local gzip-compressed tar file, direct public HTTPS archive or GitHub repository at a full commit ID. The application SHALL validate every physical archive entry, require the matching revision for a pinned repository, and submit only the selected manifest bytes for review. It SHALL NOT extract or execute source files. Equal manifest bytes SHALL receive the same digest for every source.

#### Scenario: Same package across sources

- **WHEN** the same package appears in a directory, archive or repository export
- **THEN** the review identifies the selected source and a single common content digest
- **AND** no host checkout, external package tooling or runtime download is required

#### Scenario: Rejected source

- **WHEN** the archive is malformed, linked, oversized, duplicated or path escaping, or the expected revision is absent or differs
- **THEN** publication is refused and the prior inventory remains intact

### Requirement: Explicit package collection selection

A collection SHALL list one to 32 distinct valid member names and contain each selected member under its own name. Kuru SHALL require unambiguous selection, check the selected document's name and keep the installed identity on update.

#### Scenario: Select and update a member

- **WHEN** a person selects a name from a collection and later updates without an alternate source
- **THEN** Kuru reads that same member and requires fresh review before replacing the approved document

#### Scenario: Ambiguous collection

- **WHEN** multiple members exist without a selection or a collection and package share the root
- **THEN** the operation identifies the ambiguity without changing the inventory
