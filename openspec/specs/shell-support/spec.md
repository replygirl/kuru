# shell-support Specification

## Purpose
Define executable-derived shell completions and manual output, their exact native release envelopes, and the checks that keep installed support paired with its executable.

## Requirements

### Requirement: CLI-derived shell and manual output

Kuru SHALL generate Bash, Zsh, Fish and PowerShell completion content and a man page from its authoritative current Clap command definition.

#### Scenario: Generate command reference files
- **WHEN** the delivery task builds completions or the manual from the CLI
- **THEN** Generation MUST remain deterministic for a given executable version and MUST run without project configuration, workspace trust approval, memory ownership, provider activity, tool startup or network access. The generated man page SHALL describe the current nested commands and options rather than a separate hand-maintained list.
- **AND** Generated completion scripts SHALL use Kuru's pure embedded answer endpoint by default and MAY explicitly use a separately installed completion-answering executable instead. The default mode MUST NOT require installing that separate executable.

#### Scenario: Pure output without a project
- **WHEN** a release executable generates each supported shell completion or its man page from a directory with no Kuru project or private state
- **THEN** it emits bounded current-CLI content to stdout without creating state, requesting authority or contacting a provider.

#### Scenario: Command changes
- **WHEN** a CLI command or option changes in the executable used to generate a release
- **THEN** the generated support output reflects that executable's command tree without editing a separate template.

#### Scenario: Self-hosted completion answer
- **WHEN** a generated Bash, Zsh, Fish or PowerShell completion script asks Kuru for candidates
- **THEN** the hidden pure endpoint returns candidates in that shell's protocol without loading project state, and an explicit external-executable script remains available.

### Requirement: Exact shell-support archive content

Each native release target SHALL pair its executable archive with one bounded target-specific Unix tar.gz or Windows ZIP shell-support envelope containing exactly five regular files: `completions/kuru.bash`, `completions/_kuru`, `completions/kuru.fish`, `completions/kuru.ps1` and `man/kuru.1`.

#### Scenario: Check the shell support payload
- **WHEN** the distribution tooling builds or reads an archive of shell integrations
- **THEN** Each envelope MUST reject missing, extra, duplicated, linked, traversing, oversized or corrupt members. Its uncompressed files SHALL match generation from its own selected target executable; different targets need not produce equal bytes.

#### Scenario: Target-paired output agreement
- **WHEN** the release candidate collects generated support files from its supported native builds
- **THEN** it rejects a sidecar that differs from its paired target executable and publishes exactly one checked five-file envelope per target without requiring other targets' bytes to match.

#### Scenario: Unsafe support member
- **WHEN** a support envelope contains an unexpected or unsafe member, or fails its release checksum
- **THEN** installation refuses it before executable replacement or support publication.

### Requirement: Descriptive command metadata and finite choices

Every visible CLI command and argument SHALL explain its purpose and relevant consequences. Terminal help, completion answers and the installed manual MUST agree on finite choices. Framework descriptions MUST derive their roles from the shipped definition. Structured and multi-identifier operations SHALL provide examples in long help and the manual. These surfaces MUST remain pure.

#### Scenario: Learn a command without opening a project
- **WHEN** a caller requests help, a completion answer or the manual with invalid workspace settings
- **THEN** the command tree provides the declared choices and descriptive help without opening memory or querying a provider
- **AND** the internal completion endpoint remains hidden.

#### Scenario: Use documented inputs
- **WHEN** a caller parses a published example, a mixed-case built-in mode or a provider-specific model or effort
- **THEN** the CLI accepts the established syntax and keeps model and effort open
- **AND** an invalid closed value reports the available choices.

#### Scenario: Add a command
- **WHEN** a visible command or argument lacks a description or a finite input omits its choices
- **THEN** the command-tree check fails and identifies the affected input.
