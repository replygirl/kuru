# native-secret-storage Delta

## ADDED Requirements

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
