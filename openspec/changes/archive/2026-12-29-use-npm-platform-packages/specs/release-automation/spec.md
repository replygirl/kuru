# Spec Delta

## MODIFIED Requirements

### Requirement: Registry publication authority

Only the Release workflow on main SHALL publish releases of `@replygirl/kuru` and its native packages. It MUST check public registry prerequisites for every name before committing a new version and restrict trusted npm publication to a dedicated job after GitHub publication. The job SHALL use the exact verified candidate's packages with scripts disabled and no stored npm token.

#### Scenario: Organization registration

- **WHEN** the public npm registry returns valid registrations for the launcher and each platform package
- **THEN** the check accepts each exact scoped name regardless of individual maintainer logins

#### Scenario: Owner setup missing

- **WHEN** the registry cannot confirm the public package under the exact expected scope and name
- **THEN** preparation fails before a version write and reports how to check publisher setup

#### Scenario: Tampered candidate package

- **WHEN** a package differs from the inventory prepared from the selected version
- **THEN** no version is offered for publication and package contents never execute under publishing authority

### Requirement: Recoverable npm release

The publisher SHALL reconcile each package name and release version against its prepared integrity before writing any missing version. The launcher SHALL become current only after every platform package matches under its own `latest` tag. Mismatches MUST halt publication. A retry MUST preserve existing matching versions and any newer release.

#### Scenario: Interrupted platform sequence

- **WHEN** a run stops after two carrier versions are published
- **THEN** a rerun publishes only the missing versions and then the stable launcher

#### Scenario: Independent package histories

- **WHEN** a package has a conflicting integrity, an unexpected current tag on the selected release or a newer version, or a current launcher lacks a matching native package
- **THEN** the publisher stops before any write even if the other names are ready
- **AND** historical platform prereleases of the launcher never count as a matching native package

#### Scenario: Interrupted reply

- **WHEN** the registry applies a publication but its response is lost
- **THEN** exact registry evidence permits recovery without replacing the package

#### Scenario: Delayed retry

- **WHEN** a newer release is already published
- **THEN** recovery cannot move current users to an older version or modify that newer release

#### Scenario: Registry visibility lags publication

- **WHEN** the registry still reports the previous inventory after a publish
- **THEN** the publisher SHALL retry only the read a bounded number of times and advance only after confirming every earlier version and the newly offered bytes
- **AND** missing confirmation MUST stop the run without another publish attempt for those bytes

#### Scenario: Publisher fails without registry confirmation

- **WHEN** the npm client exits unsuccessfully, receives a signal or stops making progress and the expected bytes cannot be confirmed
- **THEN** the publisher SHALL identify the unconfirmed version and report the available cause without exposing identity tokens, private diagnostic text or registry responses
- **AND** the recovery instructions SHALL distinguish checking the registry from fixing an authentication failure
