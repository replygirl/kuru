# sealed-project-memory Specification

## Purpose
Protect project memory text in native storage and its backups while preserving checked identity, authorized access and recovery.

## Requirements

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

### Requirement: Private reconstruction of sealed history

Existing history SHALL be rebuilt in a separate private stage. Every protected payload MUST be sealed before it reaches the replacement engine, including historical, private and candidate values. A completed stage MUST match the source's retained logical revisions and branches. Incomplete, ambiguous or unsupported histories MUST be refused with the original retained.

#### Scenario: A conversation was later forgotten
- **WHEN** a user asks to seal a project whose old revision still holds that conversation
- **THEN** the protected history preserves both the older record and the later removal without copying readable chunks to the replacement

#### Scenario: Candidate and usage refs
- **WHEN** conversion reads independent candidate and usage branches
- **THEN** their base relationships and separate records survive, including proved merges, and no candidate is promoted by conversion

#### Scenario: Unverified source or incomplete replay
- **WHEN** a source has an unsupported table or working set, or a replacement revision fails verification
- **THEN** the operation refuses the replacement and the original remains available for diagnosis or retry

### Requirement: Explicit existing project sealing
A Kuru owner SHALL convert an existing plain project only on an explicit maintenance request, after verifying its directory key. The owner SHALL authenticate and independently reopen the complete private replacement before removing any plaintext. It SHALL preserve the original project and keep unrelated recovery inputs, exports, retained backups and directory credentials untouched.

#### Scenario: No usable key
- **WHEN** the keychain cannot admit a new sealing request
- **THEN** authorization stops before starting a database or changing a project file, with the original typed refusal

#### Scenario: Occupied project
- **WHEN** a service client, surviving native lease or unresolved joint transaction prevents exclusive access
- **THEN** the project is unchanged and publication cannot proceed

#### Scenario: Complete replacement
- **WHEN** the exact original and the reopened protected tree have been verified
- **THEN** only the selected project is replaced, the prior instance and checked revision links still resolve, and the predecessor is removed before success

#### Scenario: Other interrupted images
- **WHEN** the same project retains an unverified staging or recovery directory
- **THEN** the conversion is refused and the operator is directed to preserve and inspect that copy

### Requirement: Managed project recovery
The project owner SHALL admit a supplied recovery key only for an existing, matching sealed identity, including on a machine without the directory marker or native credential. Existing plaintext stores MUST open without native credential access when sealing is selected for new stores. First creation under that setting SHALL require a verified key and a completed first-use handoff.

#### Scenario: Cold recovery
- **WHEN** a starter supplies the directory recovery key for an existing protected project on a fresh machine
- **THEN** the owner can read the project using that key without a native credential, directory enrollment or a replacement project

#### Scenario: A live owner exists
- **WHEN** the supplied key is invalid, the store was replaced or the selected project is plaintext
- **THEN** the caller cannot claim successful recovery by attaching to that owner, and other clients continue normally

#### Scenario: Unattended first creation
- **WHEN** a new project requires sealing but no interactive handoff has completed in this data directory
- **THEN** the owner refuses creation and reports that an interactive first use is required

### Requirement: Terminal sealing and recovery
Kuru SHALL warn before explicitly sealing an existing project and require an affirmative conversion choice. The first seal in a data directory SHALL also require a person to receive and acknowledge the recovery key outside conversation. Recovery MUST use explicit hidden input. Recovery material MUST NOT enter command arguments, saved prompts, activity diagnostics or ordinary output.

#### Scenario: First use
- **WHEN** a person chooses sealing and the directory has no confirmed key
- **THEN** Kuru explains that losing both copies loses access, displays the key at a terminal and waits for a separate acknowledgement before sealing

#### Scenario: Unattended first seal
- **WHEN** an unattended command would seal the first project in the data directory
- **THEN** the command stops with guidance, even with the conversion confirmation flag, and no project is created or converted

#### Scenario: Explicit existing project
- **WHEN** a person invokes `kuru memory seal`
- **THEN** Kuru names the plaintext predecessor removed after validation and publication, prior backups, exports and preserved SQLite input before accepting a conversion

#### Scenario: Hidden recovery
- **WHEN** a user supplies the recovery option for a supported project or backup operation
- **THEN** the terminal obtains the key without echo and hands it to the project memory boundary alone
