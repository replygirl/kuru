## ADDED Requirements

### Requirement: Script-free installation of native npm packages

The delivery package SHALL produce `@replygirl/kuru` and matching platform packages from a complete verified release candidate. npm SHALL select only the matching native payload, which MUST equal the final release executable. The launcher MUST preserve arguments, standard streams, signals and exit status. Neither installation nor execution may require a lifecycle script or later download.

#### Scenario: Supported platform

- **WHEN** a person installs the wrapper with optional dependencies enabled
- **THEN** npm selects only the exact matching platform package, preserving executable bytes, and launch works offline with no extra network operation or process owner for Kuru's detached service

#### Scenario: Unsupported or incomplete installation

- **WHEN** a platform is unsupported, the native package is absent or the package identity differs
- **THEN** the launcher refuses with actionable guidance and never downloads or runs an unrelated program

#### Scenario: Inconsistent release candidate

- **WHEN** a platform archive is missing, substituted or inconsistent with the checked checksum manifest
- **THEN** assembly refuses to produce a complete npm candidate

## MODIFIED Requirements

### Requirement: Package-manager ownership refusal

Unix self-update MUST check exact resolved mise and Homebrew roots. Unix and Windows MUST recognize the resolved npm package layout. All managed installations SHALL refuse before network, build, staging or update-state effects and identify the manager and upgrade command. Preserve existing checked file, single-link, parent identity, user ownership and access checks for unmanaged Unix installations and existing Windows behavior outside npm.

#### Scenario: Managed release or source update

- **WHEN** either self-update mode runs from a resolved mise or Homebrew installation, including a symlink alias
- **THEN** it refuses with the owning manager's actionable command and leaves executable bytes, identity and inventory unchanged without release requests, source builds or update-state creation

#### Scenario: Unsafe unmanaged destination

- **WHEN** a non-manager installed object is a link, foreign-owned file, changed identity or is in a parent without replacement access
- **THEN** checked preflight refuses before self-update effects and preserves all existing objects

#### Scenario: Component boundaries and existing installations

- **WHEN** an ordinary checked user-owned installation has path components resembling but outside manager installation roots
- **THEN** it retains its verified release/source behavior without being falsely classified as package-manager-owned

#### Scenario: npm owns a Unix or Windows installation

- **WHEN** the running native executable resides in the matching resolved npm package
- **THEN** update and advisory paths identify npm and its upgrade command, including through an alias, without treating an environment variable or unrelated path resemblance as ownership
