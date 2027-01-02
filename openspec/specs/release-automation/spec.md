# release-automation Specification

## Purpose
Prepare and publish reproducible Kuru releases from reviewed main history using
manual dispatch, conventional versions, signed commits, complete verified
artifacts, and generated release notes with recoverable publication steps.

## Requirements

### Requirement: Deliberate conventional version preparation

The release workflow SHALL run only through manual dispatch with one auto, major, minor or patch strategy input. It SHALL calculate versions from conventional history without modifying the repository during calculation and automatically recognize an existing release candidate at the selected commit.

#### Scenario: Initial release already matches the manifest
- **WHEN** computed version equals the workspace version and no release exists
- **THEN** preparation uses the unchanged validated commit without fabricating a version change

#### Scenario: Version calculation does not return a version
- **WHEN** Cocogitto returns a no-op message or invalid version for new history
- **THEN** the workflow fails before remote mutation

#### Scenario: Rerun after a version commit or tag exists
- **WHEN** the original release run is retried
- **THEN** preparation preserves its original source and selected version without requiring resume inputs

### Requirement: Immutable validated release identity

The workflow SHALL create signed version commits using an expected main head, validate the exact candidate commit, and bind every archive and deployment to that commit. Recovery SHALL recognize an existing direct version commit only when its parent, release message and full tree match the expected stamp.

#### Scenario: Main changes during preparation
- **WHEN** unrelated history moves main before the API commit
- **THEN** the expected-head comparison rejects mutation and the release stops

#### Scenario: Lost version commit response
- **WHEN** the API accepted the exact version commit but the runner failed before recording its SHA
- **THEN** retry reuses that commit without another mutation, even if later unrelated commits advanced main

#### Scenario: Conflicting existing tag
- **WHEN** the selected tag resolves to another commit
- **THEN** publication fails without deleting or changing the existing tag

### Requirement: Complete recoverable publication

The workflow SHALL verify one expected native archive and checksum sidecar for every target in the authoritative release catalog, generate the complete `SHA256SUMS` manifest and release notes, and assemble them into one attempt-scoped candidate artifact without making a remote release write.

#### Scenario: Publish or resume a release
- **WHEN** the release workflow processes a dispatch or retries a previous run
- **THEN** It SHALL publish only from the sole promotion job after native acceptance of every target, native Homebrew acceptance on its supported targets, and documentation build and deployment have succeeded.
- **AND** Final publication SHALL revalidate the candidate, preserve complete-draft digest checks, and reuse a complete matching published release without replacing its notes, tag, or assets. Post-publication checks and tap updates SHALL retain their separate failure and recovery outcomes.

#### Scenario: Incomplete or corrupted artifacts
- **WHEN** an expected archive, checksum sidecar, checksum-manifest entry, or notes file is missing, unexpected, malformed, or invalid
- **THEN** candidate assembly or final revalidation fails and no public release is created.

#### Scenario: Required staged acceptance fails
- **WHEN** native staged acceptance, Homebrew acceptance, documentation build, or documentation deployment fails or is interrupted
- **THEN** the promotion job does not run and no draft is promoted to a public release.

#### Scenario: Retry after partial preparation
- **WHEN** a maintainer reruns an interrupted release workflow after a candidate or private draft was prepared
- **THEN** the workflow preserves the selected identity, reuses only matching validated state, and completes missing publication steps without replacing an existing published release.

#### Scenario: Publication succeeded before the runner failed
- **WHEN** retry finds a published release with the exact immutable tag, source marker, and complete valid asset metadata
- **THEN** the promotion job succeeds without remote writes and post-publication verification or tap updates can resume.

#### Scenario: Retired target archive in the candidate
- **WHEN** a candidate contains an archive or checksum sidecar for a target that is not in the release catalog, such as `x86_64-apple-darwin`
- **THEN** candidate assembly rejects it as an unexpected asset and no public release is created.

### Requirement: Accurate release notes and instructions

Release notes SHALL use supported Communiqué configuration and include initial implementation context for the first release. Documentation SHALL describe required release credentials and direct binary installation, including explicit versions and local release directories, without repository-visibility commentary.

#### Scenario: Initial commit contains the harness
- **WHEN** the first release has no previous version tag
- **THEN** notes generation receives the root commit inventory in addition to later conventional history

#### Scenario: Installation from a downloaded release
- **WHEN** a user has the matching native archive and checksum manifest in a local directory
- **THEN** the documented installer can use that directory and explicit version without a compiler or a network request

### Requirement: Staged Windows release gate

The Release workflow SHALL verify the exact staged Windows ZIP from the selected version commit through native mise before documentation deployment and public release promotion. The staged gate MUST use the complete candidate artifact selected for final publication, remain bounded and isolated, and MUST NOT be represented as verification of an actual public download.

#### Scenario: Staged Windows verification succeeds
- **WHEN** native mise selects the simulated exact release metadata, downloads the staged candidate ZIP, verifies its checksum, installs it, and its bundled runtime and persistent offline behavior pass
- **THEN** documentation deployment may proceed while final publication remains gated on every other required result

#### Scenario: Staged Windows verification fails
- **WHEN** candidate identity, checksum, installation, runtime, persistence, or owned cleanup fails
- **THEN** documentation deployment and public release promotion do not run

#### Scenario: Staged release run resumes
- **WHEN** a maintainer reruns an interrupted release workflow before publication
- **THEN** the rerun remains bound to the original selected commit and a complete validated candidate without requiring an existing public release

### Requirement: Complete immutable shell-support release inventory

Release candidate assembly SHALL require one versioned support envelope paired with each existing native executable archive, with exactly one checksum-manifest entry per sidecar and no unexpected assets.

#### Scenario: Assemble the shell support assets
- **WHEN** the release process collects the required shell integrations
- **THEN** It SHALL verify one core archive and one paired decoded support inventory for every target in the release catalog, and each sidecar's generated content against its paired target build, before final publication.
- **AND** The staged and published-download verifiers SHALL check the exact immutable support assets selected for the release without weakening the existing executable archive member inventory or native offline-runtime gates.

#### Scenario: Incomplete candidate
- **WHEN** any target's paired support envelope, checksum entry or expected generated file is missing or inconsistent with that target's executable
- **THEN** candidate assembly fails before the release can be published.

#### Scenario: Published asset differs
- **WHEN** a published support envelope differs from the release's immutable checksum or exact member inventory
- **THEN** post-publication verification reports that failure without mutating or unpublishing the release.

### Requirement: Signed candidate reuse

Release automation SHALL finish native publisher signing before final archive and
checksum creation, retain each signed native package with its selected source
commit, version and target, and reuse that exact validated package on a retry of
the same release run. It MUST NOT replace accepted artifacts with newly timestamped
signatures or mutate public assets. The existing single manual workflow and its
staged native and documentation gates SHALL remain authoritative.

#### Scenario: Rerun all jobs after signing
- **WHEN** a release run already has a matching retained signed target package
- **THEN** the build/signing path restores and validates it instead of signing another copy.

#### Scenario: Retained package has a conflicting identity
- **WHEN** its source commit, target, version, inventory or digest differs
- **THEN** retry fails before candidate assembly or publication.

### Requirement: Post-publication tap recovery

Tap publication SHALL follow successful release promotion and remain recoverable
by rerunning the original release workflow. A tap failure SHALL report failure
without changing or unpublishing the release. Recovery of an already public
release SHALL use its public manifest rather than newly produced local artifacts.

#### Scenario: Tap update fails after release publication
- **WHEN** the release is public but a tap update fails
- **THEN** retry validates the immutable public release and completes only the missing tap update.

### Requirement: Attested final candidate

The Release workflow SHALL issue GitHub artifact attestations for every final release archive and SHA256SUMS. Signed evidence SHALL bind the exact subjects to the authorized workflow, the dispatch commit and the source commit selected for compilation. A separate verifier SHALL enforce these checks before staged acceptance and promotion.

#### Scenario: Version bump changes the compiled source

- **WHEN** a dispatch on main creates a new version commit
- **THEN** standard provenance identifies the dispatch and a signed Kuru statement identifies both commits and the version
- **AND** subjects include each final signed native and support archive by file name and digest and the exact checksum file
- **AND** a changed archive or checksum byte, different source identity, workflow or missing or duplicate subject blocks acceptance

#### Scenario: Rerun reuses a signed archive

- **WHEN** release recovery reuses immutable signed assets for the selected version commit
- **THEN** the attested bytes match the reused archives without rebuilding or replacing them
- **AND** verification failure leaves previously published assets and tags intact

### Requirement: Restricted release attestation authority

The dedicated signing job SHALL consume the assembled candidate without checking out or compiling source. Only that job SHALL receive attestation write permission. Build jobs SHALL have no attestation signing authority. External actions at this boundary SHALL be pinned by full commit.

#### Scenario: Attestation workflow drifts

- **WHEN** an action pin is removed, the signer or verifier is missing, build permissions expand to signing, or staged acceptance can bypass verification
- **THEN** repository contract checks reject the workflow
- **AND** installation, offline launch and updates from previous releases continue without any new attestation prerequisite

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

- **WHEN** the npm client reports success but the public record still shows the previous inventory
- **THEN** the publisher SHALL check all six records after each upload and MAY submit the next platform in sequence while acknowledged platforms await confirmation
- **AND** a mismatch, unreadable inventory or lost confirmed version MUST stop further uploads
- **AND** the publisher SHALL retry only reads within a shared bounded wait for the platforms and require a complete matching inventory of all five before verifying downloads
- **AND** it SHALL recheck all six records after platform downloads before offering the launcher and require confirmation of the launcher within its own bounded wait

#### Scenario: Unresolved platform acknowledgements

- **WHEN** several platform uploads succeed but any platform remains unconfirmed when the wait expires
- **THEN** the publisher MUST identify the missing versions and stop without publishing the launcher or repeating any write in that run

#### Scenario: Uncertain response while other platforms are pending

- **WHEN** a platform upload fails or its response is lost while earlier acknowledged platforms await visibility
- **THEN** the publisher MUST suspend uploads and check the complete inventory in a short bounded window for the exact uncertain version
- **AND** it MUST stop if that version cannot be confirmed and otherwise still require confirmation of all pending platforms before verifying downloads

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
