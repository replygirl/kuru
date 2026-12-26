## ADDED Requirements

### Requirement: Attested final candidate

The Release workflow SHALL issue GitHub artifact attestations for every final release archive and SHA256SUMS. Signed evidence SHALL bind the exact subjects to the authorized workflow, the dispatch commit and the source commit selected for compilation. A separate verifier SHALL enforce these checks before staged acceptance and promotion.

#### Scenario: Version bump changes the compiled source

- **WHEN** a dispatch on main creates a new version commit
- **THEN** standard provenance identifies the dispatch and a signed Kuru statement identifies both commits and the version
- **AND** subjects include each final signed native and support archive by file name and digest and the exact checksum file
- **AND** a changed archive or checksum byte, different source identity, workflow or missing or duplicate subject blocks acceptance

#### Scenario: Rerun reuses a signed archive

- **WHEN** release recovery reuses immutable signed assets for the selected version commit
- **THEN** the attested bytes match the reused archives without rebuilding or replacing them
- **AND** verification failure leaves previously published assets and tags intact

### Requirement: Restricted release attestation authority

The dedicated signing job SHALL consume the assembled candidate without checking out or compiling source. Only that job SHALL receive attestation write permission. Build jobs SHALL have no attestation signing authority. External actions at this boundary SHALL be pinned by full commit.

#### Scenario: Attestation workflow drifts

- **WHEN** an action pin is removed, the signer or verifier is missing, build permissions expand to signing, or staged acceptance can bypass verification
- **THEN** repository contract checks reject the workflow
- **AND** installation, offline launch and updates from previous releases continue without any new attestation prerequisite
