## ADDED Requirements

### Requirement: Registry publication authority

Only the Release workflow on main SHALL publish `@replygirl/kuru`. It MUST check public registry prerequisites before committing a new version and restrict trusted npm publication to a dedicated job after GitHub publication. The job SHALL use the exact verified candidate's packages with scripts disabled and no stored npm token.

#### Scenario: Owner setup missing

- **WHEN** the package or expected owner cannot be confirmed
- **THEN** preparation fails before a version write and reports how to check publisher setup

#### Scenario: Tampered candidate package

- **WHEN** a package differs from the inventory prepared from the selected version
- **THEN** no version is offered for publication and package contents never execute under publishing authority

### Requirement: Recoverable npm release

The publisher SHALL reconcile all versions against the prepared integrity values before writing any missing version. The stable package SHALL become current only after every platform package matches. Mismatches MUST halt publication. A retry MUST preserve existing matching versions and any newer release.

#### Scenario: Interrupted platform sequence

- **WHEN** a run stops after two carrier versions are published
- **THEN** a rerun publishes only the missing versions and then the stable launcher

#### Scenario: Interrupted reply

- **WHEN** the registry applies a publication but its response is lost
- **THEN** exact registry evidence permits recovery without replacing the package

#### Scenario: Delayed retry

- **WHEN** a newer release is already published
- **THEN** recovery cannot move current users to an older version or modify that newer release
