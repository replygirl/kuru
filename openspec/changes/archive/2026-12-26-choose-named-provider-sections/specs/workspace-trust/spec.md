## ADDED Requirements

### Requirement: Approve a named destination before use

An automatic repository contribution to a selected API connection SHALL put the effective tuple and its supplying origins under exact-root workspace trust. Kuru MUST require applicable approval before activating the selected target, looking up credentials or making a request. A route absent from the invocation MUST NOT cause a credential lookup or connection.

#### Scenario: Override a single field

- **WHEN** a project overrides only the selected section's endpoint or credential variable
- **THEN** the provider operation requires review and a later change invalidates the previous grant
- **AND** an unrelated inactive section cannot redirect the request.

#### Scenario: Bind a mixed target privately

- **WHEN** a caller's reference supplies the target and the project supplies another field
- **THEN** workspace approval binds that target by digest without displaying its value
- **AND** changing the referenced target requires new review.

#### Scenario: Leave dormant variables alone

- **WHEN** the selected provider has an approved target and an unrelated provider contains a syntactically valid reference to an absent variable
- **THEN** the selected route can run without resolving that reference
- **AND** selecting the affected route requires a usable value before sending anything.
