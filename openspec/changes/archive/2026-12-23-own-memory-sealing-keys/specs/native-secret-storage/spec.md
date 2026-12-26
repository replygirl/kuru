# Spec Delta

## ADDED Requirements

### Requirement: Distinct native memory keys

The platform SHALL bind memory key records to a fixed Kuru service, an opaque key identity and a distinct bounded envelope. Existing MCP addresses and bytes MUST stay compatible. Memory key resolution SHALL reject a missing, denied, unavailable or wrong key distinctly and keep secret bytes out of diagnostics, files and receipts.

#### Scenario: Equal opaque identifiers across services
- **WHEN** both services receive the same opaque account
- **THEN** they select distinct native records and each rejects a transferred envelope from the other service

#### Scenario: Retrieval fails
- **WHEN** the native entry is missing, inaccessible, unavailable or mismatched
- **THEN** resolution returns specific guidance without replacement, material disclosure or a plaintext alternative

### Requirement: One acknowledged directory key

A new seal SHALL require a verified native key serialized under the retained private data directory. The first use MUST wait for the user to receive a recovery key and acknowledge the loss warning. Subsequent use MUST reuse that key without redisplaying it. An existing store or backup identity SHALL also resolve through its matching recovery key alone, independent of local directory state.

#### Scenario: First use is unattended
- **WHEN** a first seal has no recovery recipient
- **THEN** initialization refuses before provisioning or authorizing any store

#### Scenario: Two initializers or an interrupted handoff
- **WHEN** two checked owners request a key or receipt of the recovery key fails
- **THEN** only one verified identity can become usable and a pending handoff requires an interactive retry of that exact identity

#### Scenario: A backup moves to another machine
- **WHEN** the existing backup requests its recorded identity with the correct recovery key and no local marker
- **THEN** it obtains that same key without touching the local keychain or enrolling the key for new seals
