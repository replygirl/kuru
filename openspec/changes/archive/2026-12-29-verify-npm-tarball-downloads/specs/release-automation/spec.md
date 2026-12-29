# Spec Delta

## MODIFIED Requirements

### Requirement: Recoverable npm release

The publisher SHALL reconcile each package name and release version against its prepared integrity before writing any missing version. The launcher SHALL become current only after every platform package matches under its own `latest` tag and its anonymous download matches the prepared bytes. Success SHALL require the same download check for the launcher. Mismatches MUST halt publication. A retry MUST preserve existing matching versions and any newer release.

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

#### Scenario: Native tarball lags its registry record

- **WHEN** npm lists the correct version and integrity but a platform tarball still returns HTTP 404
- **THEN** the publisher retries only the unavailable download within a bounded window and withholds the launcher until every native download matches and the registry inventory is still current
- **AND** exhausting the window or observing conflicting bytes stops the job without repeating an upload

#### Scenario: Recovery after the launcher is visible

- **WHEN** all six package records already match on a rerun
- **THEN** the job verifies every public tarball without publishing anything and fails if a download cannot be verified
