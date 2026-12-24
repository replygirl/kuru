# Spec Delta

## ADDED Requirements

### Requirement: Inspect retained versions and verified wording

Memory history SHALL provide the full provenance of a named reachable revision without changing memory. Part wording MAY be shown only when a single stored identity at that revision matches its recorded instruction digest. Otherwise Kuru SHALL distinguish a recorded digest from unavailable wording. Inspection MUST exclude unrelated state, private messages and reasoning.

#### Scenario: Inspect an operation

- **WHEN** a person selects a revision from history in a terminal or on the command line
- **THEN** both show the same revision, operation, version, author label, session, turn and per-write author evidence where recorded
- **AND** unrecorded and storage-only entries stay distinct without borrowing the current version

#### Scenario: Instruction evidence

- **WHEN** a part's identity and instruction digest match its unique retained entry
- **THEN** inspection shows its instruction without showing other members or private contributions
- **AND** a generated relationship instruction or a mismatching part entry shows the digest and explains that wording was not kept at that revision

#### Scenario: Compare without launching

- **WHEN** a person checks the selected pool's wording before opening a session
- **THEN** the command identifies differing authored IDs and the installed version without starting a provider, creating a session, adopting text or changing the revision

#### Scenario: Mode selection

- **WHEN** a person browses modes
- **THEN** the selected definition shows the profile and shared prompt digests in compact form with any label
- **AND** search and selection still use canonical names, and version displays stay out of the conversation and store status
