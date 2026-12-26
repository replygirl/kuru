## ADDED Requirements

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
