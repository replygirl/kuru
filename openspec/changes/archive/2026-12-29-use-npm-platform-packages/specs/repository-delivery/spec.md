# Spec Delta

## MODIFIED Requirements

### Requirement: Script-free installation of native npm packages

The delivery package SHALL produce `@replygirl/kuru` and distinct `@replygirl/kuru-<os>-<cpu>` packages from a complete verified release candidate. The launcher MUST pin each optional dependency to its own exact stable version. npm SHALL select only the matching native payload, which MUST equal the final release executable. The launcher MUST preserve arguments, standard streams, signals and exit status. Neither installation nor execution may require a lifecycle script or later download.

#### Scenario: Supported platform

- **WHEN** a person installs the wrapper with optional dependencies enabled
- **THEN** npm selects only the exact matching platform package, preserving executable bytes, and launch works offline with no extra network operation or process owner for Kuru's detached service

#### Scenario: Shared project lockfile

- **WHEN** a project generates a clean npm lock on one supported host and runs `npm ci` with optional dependencies on another
- **THEN** the same lock records every package by its own name and exact release version with OS, CPU and applicable libc constraints
- **AND** a fresh install downloads only the launcher and matching native tarball for Kuru without changing the lock

#### Scenario: Unsupported or incomplete installation

- **WHEN** a platform is unsupported, the native package is absent or the package identity differs
- **THEN** the launcher refuses with actionable guidance and never downloads or runs an unrelated program

#### Scenario: Inconsistent release candidate

- **WHEN** a platform archive is missing, substituted or inconsistent with the checked checksum manifest
- **THEN** assembly refuses to produce a complete npm candidate
