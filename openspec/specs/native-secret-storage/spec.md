# native-secret-storage Specification

## Purpose
Define Kuru's generation-checked MCP, subscription and messaging credentials and immutable memory keys in separate native services. Keep secrets out of configuration, Dolt, catalog caches and diagnostics. Restrict recovery disclosure to the acknowledged handoff and preserve safe publication across process restarts and cancellation.

## Requirements

### Requirement: MCP credentials use the native operating-system secret store

Kuru SHALL store MCP access tokens, refresh tokens, dynamically registered client secrets and their nonsecret binding metadata behind one `kuru-platform` native secret-store interface backed by the canonical user credential facility on each supported operating system.

#### Scenario: Access an MCP login secret
- **WHEN** the MCP credential service needs to store or recover a secret
- **THEN** Records MUST be service-namespaced to Kuru, keyed by a domain-separated opaque alias/binding identity, owner accessible, bounded and redacted from Debug, errors and projections. Kuru MUST NOT write this material to configuration, the workspace, Dolt, catalog caches, logs, command output or a plaintext fallback.

#### Scenario: Credential is published on a supported host
- **WHEN** a valid login completes and the supported operating-system secret store is available
- **THEN** a later Kuru process can retrieve the exact bound credential through the native interface while ordinary files, configuration projection and diagnostics contain no token or client secret

#### Scenario: Native secret store is unavailable
- **WHEN** the platform credential facility is missing, locked, denied or unsupported
- **THEN** OAuth login and refresh are unavailable with actionable platform guidance, no plaintext or session-only token is retained, and configured static-header MCP aliases remain independently usable

### Requirement: Secret replacement is generation checked and cancellation safe

The native secret-store interface SHALL support exact existing-only read, expected-absence create, generation-checked replace and generation-checked delete operations with a caller-supplied binding and generation.

#### Scenario: Replace a stored credential
- **WHEN** the client updates an existing generation of a native secret
- **THEN** Create MUST fail stale if the exact record already exists; replace and delete MUST fail stale unless the existing record has the expected generation.
- **AND** Connector publication MUST prevent an older refresh or login from overwriting a newer credential or resurrecting a logged-out alias, and once a rotating token response is accepted it MUST settle the bounded store replacement before reporting cancellation.

#### Scenario: Concurrent first login wins creation
- **WHEN** two first-login operations both observe absence and one creates the exact alias record first
- **THEN** the second expected-absence create fails stale and cannot overwrite the winner

#### Scenario: Refresh races logout
- **WHEN** a refresh prepared from generation A overlaps a completed logout or a newer login generation
- **THEN** the stale refresh cannot republish generation A or its replacement and the final status reflects the later authorized operation

#### Scenario: Cancellation follows accepted rotation
- **WHEN** cancellation arrives after the authorization server accepted a refresh and returned rotated material
- **THEN** Kuru completes or reconciles the exact native-store replacement before returning cancellation and never retries the refresh request blindly

### Requirement: Native implementations preserve platform identity and isolation

Each supported native implementation SHALL validate that it is addressing Kuru's exact service/account record, map not-found separately from denied/unavailable/corrupt outcomes, and avoid broad enumeration or import of credentials belonging to other applications. Test implementations MAY use isolated fake stores with synthetic secrets but MUST exercise the same record, generation, redaction and failure contract.

#### Scenario: Identify a credential on the host
- **WHEN** a supported operating system provides the credential backend
- **THEN** Logical MCP credentials larger than one native item SHALL use generation-named native chunks behind one versioned manifest. The logical binary envelope MUST derive its maximum from every accepted client-ID, scope and secret field without escaping growth; every native item MUST remain within the supported cross-platform item bound.
- **AND** The manifest MUST bind the complete byte length, digest, generation and chunk count, MUST be the sole publication point, and MUST retain the prior committed descriptor alongside enough intent to complete or roll back an interrupted replace or delete under the connector's nonsecret cross-process lock.
- **AND** Readers MUST reject partial, mixed-generation, oversized or digest-mismatched credentials and MUST NOT fall back to plaintext files or process memory.

#### Scenario: Publication is interrupted at a native item boundary
- **WHEN** a process stops after publishing an intent, after any credential chunk, after the stable manifest, or while deleting retired chunks
- **THEN** the next locked operation returns the complete prior generation, completes the complete digest-verified new generation, or completes deletion as directed by the manifest, and never returns mixed or partial secret bytes

#### Scenario: Another application's credential exists
- **WHEN** a user's credential store contains records for another harness or service with similar account text
- **THEN** Kuru neither reads, migrates, deletes nor reports those records while operating on its own exact MCP service namespace

### Requirement: Operations on different records do not disturb each other

Kuru SHALL keep its own native credential calls from overlapping on a host whose credential facility can lose concurrent updates to different records. The exclusion MUST cover every Kuru process of the same user, and MUST end when its holder finishes or exits.

#### Scenario: Several aliases change at once on Windows
- **WHEN** threads or processes create, replace and delete records for different aliases at the same time
- **THEN** every created or replaced record reads back exactly, and no deleted record remains or returns

#### Scenario: A process exits during a credential call
- **WHEN** a Kuru process exits while it holds the exclusion
- **THEN** the next credential call proceeds, and the existing manifest recovery settles any interrupted publication

#### Scenario: The exclusion cannot be obtained
- **WHEN** the operating system refuses the shared exclusion object
- **THEN** Kuru makes no credential call and reports the native store as unavailable, not as a changed or missing credential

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

### Requirement: Isolated subscription credentials

Kuru SHALL bind each subscription credential to an opaque account in a fixed ChatGPT service distinct from MCP, memory and other programs. It SHALL use generation-checked records for credentials spanning native items. It MUST distinguish an absent facility from a locked, denied or temporarily unavailable one and refuse access without fetching foreign entries or prompting to unlock a desktop.

#### Scenario: Interrupted replacement
- **WHEN** a writer stops while installing or retiring any part of a subscription sign-in
- **THEN** the next locked operation recovers exactly one complete generation or a checked absence without combining generations or reading another identity

#### Scenario: Read-only status
- **WHEN** an inspector encounters a publication in progress or the native manifest changes while the sign-in is being read
- **THEN** it withholds that credential and neither mutates storage nor returns a stale bearer

#### Scenario: Existing MCP credentials
- **WHEN** an earlier MCP credential is opened beside a subscription entry
- **THEN** its original service, identity, limits, generation protocol and no-file fallback rule still apply

### Requirement: ChatGPT location and checked migration

Kuru SHALL keep an active ChatGPT subscription sign-in in the operating system credential facility when one exists. Only hosts without the facility may keep the existing private file. Once bound, an unavailable, locked or denied facility MUST NOT authorize plaintext fallback, credential replacement or a provider request. Login, auth, terminal status and doctor SHALL identify the location without exposing a credential.

#### Scenario: File sign-in survives an upgrade
- **WHEN** the first ordinary subscription operation opens an older file sign-in on a capable host
- **THEN** under the existing private lease it reads back and compares the entire bound native generation before replacing the file with a nonsecret marker
- **AND** stopping before or after publication preserves one authoritative sign-in and the same account on restart

#### Scenario: Locked or unavailable native account
- **WHEN** a previously bound credential cannot be opened
- **THEN** Kuru reports the specific refusal and recovery guidance without sending a provider request or rewriting credentials to a file

#### Scenario: Binding that cannot open here
- **WHEN** the private directory holds a binding copied from another directory, or a readable facility no longer has the bound item
- **THEN** status, requests and sign-out refuse and name an explicit login as the remedy
- **AND** an explicit login binds a new sign-in only while that same binding is still in place, and never opens or removes the original native item

#### Scenario: Sign out before migration
- **WHEN** the user signs out while the sign-in is still in its private file and the credential facility is locked, denied or unavailable
- **THEN** Kuru requests revocation and clears the file without opening the facility

#### Scenario: Host restart
- **WHEN** a restart gives the filesystem of the authentication directory a different device number
- **THEN** the existing binding opens the same native sign-in

#### Scenario: Host with no credential facility
- **WHEN** an isolated account signs in, refreshes and signs out without a native facility
- **THEN** status identifies the private file and retains all prior privacy, revision, pending refresh and logout guarantees

#### Scenario: Read-only inspection
- **WHEN** status or doctor observes a file sign-in or a changing native generation
- **THEN** it reports the checked location or refuses an ambiguous result without migration, network refresh or native item mutation

#### Scenario: A late refresh
- **WHEN** two processes refresh simultaneously or an earlier completion reaches storage after logout or a different sign-in
- **THEN** the existing lease, session and revision checks allow one rotation and prevent replacing the newer decision

#### Scenario: Independent credential families
- **WHEN** subscription access is unavailable
- **THEN** explicit API-key requests still use the configured environment variable and neither memory keys nor MCP credentials acquire a file fallback

### Requirement: Isolated messaging gateway credentials

Kuru SHALL store a gateway credential only in a dedicated native service with a distinct item marker and an opaque account. Operations MUST be noninteractive and generation checked. Missing, locked or inaccessible stores cannot trigger credential discovery in another service or a plaintext fallback.

#### Scenario: Same account in two services

- **WHEN** the gateway and subscription services receive the same synthetic account
- **THEN** native lookup and replacement affect only the requested service
- **AND** a record or reservation from another service cannot authorize a mutation.

#### Scenario: An old generation or unavailable service

- **WHEN** replacement or deletion uses stale evidence or a native service cannot open
- **THEN** the operation fails with its classified native error
- **AND** no current generation is silently replaced or recovered from a file.
