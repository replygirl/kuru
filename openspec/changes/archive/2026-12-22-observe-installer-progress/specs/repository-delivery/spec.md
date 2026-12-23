## ADDED Requirements

### Requirement: Bootstrap completion and progress

A compiler-free bootstrap SHALL bound release data and detect stalled downloads without a total download or decompression deadline. It MUST await the checked recovery helper's outcome before proceeding. A failed transfer, invalid frame or failed recovery MUST preserve the existing installation and its applicable recovery evidence.

#### Scenario: Large progressing archive
- **WHEN** a bounded release archive continues to arrive beyond the old total time limit
- **THEN** the bootstrap finishes downloading and checks its manifest, checksum and archive before replacing any executable

#### Scenario: Stalled release transfer
- **WHEN** a release transfer stops making progress
- **THEN** the bootstrap reports failure and does not install a partial result

#### Scenario: Windows recovery still running
- **WHEN** the trusted helper has not yet exited
- **THEN** the installer does not announce a result or begin another publication
