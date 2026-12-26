# Spec Delta

## ADDED Requirements

### Requirement: Checked sealed identity

A sealed project SHALL use a random store key wrapped under the verified directory key and checked against its original storage identity. Existing opens MUST reject missing, inaccessible, wrong or damaged key material before writing store content. Ordinary plaintext opens MUST make no keychain request and never infer encryption from user text.

#### Scenario: A copied store loses access to its native key
- **WHEN** the caller supplies no working key
- **THEN** admission fails with a specific reason, creates no replacement and preserves the existing store

#### Scenario: Recovery with another local identity
- **WHEN** the recorded key identity matches the recovery input
- **THEN** the owner opens the sealed values without writing key material to local records or requiring native lookup

### Requirement: Authenticated memory text

The owner SHALL seal conversation and private message bodies, notes, summaries, saved prompts, labels, private state, candidate writes and derived text before SQL. It MUST bind each protected field to its address and reject malformed or misplaced ciphertext. Identifiers, kinds, counts, lengths, times and native revision coordinates may remain readable.

#### Scenario: Search and private recall
- **WHEN** a reader selects eligible retained records in sealed memory
- **THEN** the owner opens the selected payloads before matching or presenting them, preserving visibility and the plaintext store's results without a readable search index

#### Scenario: Promotion and interruption
- **WHEN** a candidate records a note and a journal entry
- **THEN** storage and native staging retain only authenticated content, including before promotion, after promotion and after an interrupted owner

#### Scenario: Requested export
- **WHEN** a person explicitly exports a sealed store with valid authority
- **THEN** the normal readable export describes the logical records and contains no key material
