## MODIFIED Requirements

### Requirement: Registry publication authority

Only the Release workflow on main SHALL publish `@replygirl/kuru`. It MUST check public registry prerequisites before committing a new version and restrict trusted npm publication to a dedicated job after GitHub publication. The job SHALL use the exact verified candidate's packages with scripts disabled and no stored npm token.

#### Scenario: Organization registration

- **WHEN** the public npm registry returns a valid registration for `@replygirl/kuru`
- **THEN** the check accepts the exact scoped name regardless of individual maintainer logins

#### Scenario: Owner setup missing

- **WHEN** the registry cannot confirm the public package under the exact expected scope and name
- **THEN** preparation fails before a version write and reports how to check publisher setup

#### Scenario: Tampered candidate package

- **WHEN** a package differs from the inventory prepared from the selected version
- **THEN** no version is offered for publication and package contents never execute under publishing authority
