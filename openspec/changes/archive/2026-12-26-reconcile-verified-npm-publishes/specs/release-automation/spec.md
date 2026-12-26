## MODIFIED Requirements

### Requirement: Native npm acceptance before release

Native CI and staged acceptance SHALL install the script-free npm launcher and matching platform package through an isolated local registry on every supported target. Each host MUST verify the installed executable against the selected release bytes, run a cold offline conversation, observe an interactive terminal frame and check exit status. A failure during staged acceptance MUST prevent publication.

#### Scenario: Native installation and offline startup

- **WHEN** a supported host installs a local candidate with the pinned npm client and lifecycle scripts disabled
- **THEN** it downloads only the launcher and its matching carrier, verifies the installed image, and runs the terminal and command checks with the test registry stopped and no provider credentials

#### Scenario: Candidate discrepancy

- **WHEN** the launcher selects a mismatched version, a target is absent, the candidate bytes differ or the native checks fail
- **THEN** the native check fails before promotion and preserves the original candidate and the previous release

#### Scenario: Existing acceptance routes

- **WHEN** native npm acceptance joins the ordinary installation and release jobs
- **THEN** native signing checks, earlier release upgrade checks, Homebrew acceptance and the staged Windows mise install remain required on their respective hosts

#### Scenario: Empty build inputs on a staged runner

- **WHEN** native npm acceptance is the first task to compile Kuru on a release host
- **THEN** the task SHALL prepare both the verified speech and database archives through their owning packages before compiling the terminal fixture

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

#### Scenario: Registry visibility lags publication

- **WHEN** the registry still reports the previous inventory after a publish
- **THEN** the publisher SHALL retry only the read a bounded number of times and advance only after confirming every earlier version and the newly offered bytes
- **AND** missing confirmation MUST stop the run without another publish attempt for those bytes

#### Scenario: Publisher fails without registry confirmation

- **WHEN** the npm client exits unsuccessfully, receives a signal or stops making progress and the expected bytes cannot be confirmed
- **THEN** the publisher SHALL identify the unconfirmed version and report the available cause without exposing identity tokens, private diagnostic text or registry responses
- **AND** the recovery instructions SHALL distinguish checking the registry from fixing an authentication failure
