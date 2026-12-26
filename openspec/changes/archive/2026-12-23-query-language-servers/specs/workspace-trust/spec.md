## ADDED Requirements

### Requirement: Language server process authority

Kuru SHALL include each effective language server command authority in applicable exact-root workspace reviews and recheck the retained directory at launch. Ordinary read-only inspection of unrelated settings SHALL remain independent of this authority.

#### Scenario: A project changes the configured server

- **WHEN** a workspace changes its language server command or arguments after review
- **THEN** prior approval cannot authorize the changed server and no such process starts before renewed trust

#### Scenario: Explicit server and automatically discovered project

- **WHEN** a language command comes from user configuration, a local override, a managed setting or an explicit flag
- **THEN** the effective command, arguments and extension ownership require review for this exact workspace before use by a catalog, direct tool, turn or automatic edit observation

## MODIFIED Requirements

### Requirement: Immutable provenance-aware workspace configuration

Kuru SHALL parse user, automatic ancestor and explicit configuration and caller overrides once into an immutable, side-effect-free snapshot rooted at the exact canonical `-C` directory. It SHALL derive a canonical, versioned authority manifest from effective automatic-ancestor configuration, automatic instruction sources and each effective language server, preserving field-level final-writer provenance for security-relevant scalar and map leaves.

#### Scenario: Capturing instructions and overrides

- **WHEN** Kuru captures configuration before activation
- **THEN** the snapshot includes every CLI override including `allow_write`, `allow_shell` and `no_dream`, together with the ordered identity and exact bytes of every automatically discovered instruction source, including project-root `AGENTS.md`
- **AND** parsing and manifest derivation do not open memory, read credentials or configured environment variables, start a process, connect to a configured endpoint or inject instructions into a provider prompt

#### Scenario: Applying preferences after review

- **WHEN** model auto-resolution or runtime preferences are applied after the final snapshot
- **THEN** Kuru does not reread configuration or instruction files or add or alter authority configuration or instructions
- **AND** saved preferences can affect only mode, model and effort after preflight and cannot expand the manifest

#### Scenario: Overridden ancestor authority leaf
- **WHEN** an explicit caller value overrides one authority-bearing leaf outside language servers while an
  automatic ancestor still contributes another effective leaf in the same map
- **THEN** the manifest includes only the remaining ancestor-contributed leaf.

#### Scenario: Ordinary ancestor defaults
- **WHEN** automatic ancestors contribute only mode, model, effort, budgets,
  dreaming settings, memory offline state or timeouts and no automatic
  instruction source exists
- **THEN** no workspace-trust approval is required and ordinary startup remains
  available.

#### Scenario: Ordered automatic instructions
- **WHEN** automatic instruction sources exist at multiple ancestors including
  the canonical project root
- **THEN** one typed instruction claim binds every source identity and exact
  content in outermost-to-most-local order without a home-directory exemption.

#### Scenario: Malformed automatic configuration
- **WHEN** an automatic or explicit configuration file has a read, TOML parse,
  type, or validation error containing fake secrets or terminal controls
- **THEN** Kuru reports only a bounded escaped source label, coarse error
  category, and parser-provided line and column when available, without raw
  parser text, excerpts, values, or control characters.

### Requirement: Distinct project-local and managed provenance

Kuru SHALL discover `.kuru/config.local.toml` only at the exact canonical workspace root, and treat valid local files as explicit user authority. Managed configuration SHALL load only from an explicitly provisioned external absolute path outside the workspace. Final-leaf provenance SHALL prevent local or CLI values from reclassifying remaining repository-origin leaves and instructions as user authority.

#### Scenario: Checking a local file

- **WHEN** a local file is discovered
- **THEN** Kuru verifies that it is a bounded regular file and, inside a Git worktree, rejects it if its untracked status cannot be established
- **AND** its effective language servers require checkout review while other local authority stays outside the automatic repository trust manifest

#### Scenario: Tracked local file
- **WHEN** a repository tracks `.kuru/config.local.toml`
- **THEN** Kuru rejects the file as a local override before activation and offers a bounded remedy.

#### Scenario: Untracked local and repo authority coexist
- **WHEN** an untracked local file changes one non-language-server leaf and an ancestor config still contributes an effective MCP or tool-permission leaf
- **THEN** local authority needs no trust approval, while the remaining repository-origin claim still requires applicable workspace review.

#### Scenario: Dead repository authority
- **WHEN** an explicit local value disables a repository-contributed shell default
- **THEN** no shell authority claim is required for that now-ineffective repository value.
