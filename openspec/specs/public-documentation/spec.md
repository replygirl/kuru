# public-documentation Specification

## Purpose
Provide accessible, curated Kuru documentation with accurate setup and reference
guides, searchable static output, and interactive previews of the framework
models without publishing repository-only records or private state.

## Requirements

### Requirement: Curated public content

The documentation site MUST publish only deliberately authored product documentation from `apps/kuru-docs`. It MUST NOT automatically publish repository engineering notes, local paths, credentials, or account-specific verification records.

#### Scenario: Production build
- **WHEN** the documentation production build runs
- **THEN** HTML, search data, and machine-readable documentation contain the curated user pages and no repository-only records

### Requirement: Usable product reference

The site SHALL document working installation, authentication, terminal controls, framework concepts, memory, dreaming, configuration precedence, workspace trust, tools, MCP, A2A, and bounded/redacted provider-failure behavior with examples matching the current implementation.

#### Scenario: Find guidance for a supported workflow
- **WHEN** a person consults the published product documentation
- **THEN** It MUST explain exact-root full-manifest approval invalidation, command-specific noninteractive behavior, redacted review and diagnostic output, the non-persistent subset-only one-invocation grant, `config`'s saved-preferences omission, and that workspace trust does not provide process sandboxing or an atomic Unix cwd binding.
- **AND** It MUST state that provider failure text is classified from bounded input rather than treated as authoritative remote text. The memory reference MUST document selected-note sequence IDs and explicit forgetting as an active-view deletion that retains prior Dolt revisions and does not claim secure erasure, removal of other text, automatic expiry, or a restore command.
- **AND** It MUST explain the one-time informational memory notice, its actual-directory/control content, and that explicit project purge remains a separate confirmed managed-history operation with detailed retained-copy help.

#### Scenario: Explain connector recovery
- **WHEN** the reference describes retries or credential rotation
- **THEN** It MUST describe that catalog and completion retries are bounded by one operation deadline and finite attempts, apply only to selected rejected provider responses before a response is accepted, and do not promise replay after a stream, partial output, ambiguous transport outcome, or possibly dispatched credential refresh.
- **AND** It MUST document that `kuru memory export` produces one committed active-main snapshot of every application message and state record, identifies its revision and schema, preserves stored content including unknown fields, and does not erase or rewrite history.
- **AND** It MUST distinguish JSON as the interchange format from Markdown's equivalent rendering, explain stdout versus checked no-replacement file output, and state that uncommitted, candidate-only, prior-revision, and operational data are excluded.
- **AND** It MUST explain that, while memory opens, one plain sentence on standard error says what Kuru is doing at that moment and is removed when memory is ready, that it does not estimate completion or reduce integrity checks, that command output, including JSON, never receives it, that the only case in which it goes through standard output is an interactive session whose standard error is redirected, before the interface opens, and that library callers receive nothing, and that an unsafe legacy Unix data directory requires an owner-only permission repair before import.

#### Scenario: Selected-note retention disclosure
- **WHEN** a visitor reads the memory command reference
- **THEN** it explains how to select one stored note and that forgetting leaves prior revisions and unrelated text intact.

#### Scenario: Memory snapshot export
- **WHEN** a visitor reads the memory command reference
- **THEN** they can request a committed full-project JSON or Markdown snapshot
  without inferring that it deletes, redacts, or includes candidate working data

#### Scenario: Memory startup and legacy import
- **WHEN** a visitor encounters verified memory startup work or a legacy privacy refusal
- **THEN** the documentation distinguishes the current-activity sentence from completion and gives the applicable owner-private recovery guidance without promising an automatic repair.

#### Scenario: First use
- **WHEN** a visitor follows the first conversation guide
- **THEN** they can run the offline demo without credentials and find model discovery and authenticated setup instructions.

#### Scenario: First-run memory controls
- **WHEN** a visitor reads the memory concept reference
- **THEN** it distinguishes the informational first-run notice from consent and identifies notes, export, selected forgetting, and confirmed purge boundaries.

#### Scenario: Ancestor authority
- **WHEN** a visitor encounters a workspace-trust prompt or noninteractive refusal
- **THEN** the reference explains the approval and revocation flow without suggesting that approval confines shell process authority.

#### Scenario: Provider failure contract
- **WHEN** a visitor reads the provider protocol reference
- **THEN** it explains that completion and model-catalog failures use fixed, bounded, redacted diagnostics without exposing provider body text.

#### Scenario: Provider retry contract
- **WHEN** a visitor reads the provider protocol reference
- **THEN** it explains finite retry and Retry-After limits without claiming that Kuru replays accepted streams, ambiguous requests, or rotating credential POSTs.

### Requirement: Accessible navigation and product identity

The site SHALL provide dark and light themes, responsive navigation, local search, visible keyboard focus, readable contrast, and framework graphics with equivalent text. Decorative motion MUST respect reduced-motion preferences and MUST NOT move article content.

#### Scenario: Narrow viewport and keyboard input
- **WHEN** a visitor uses a narrow viewport or navigates with a keyboard
- **THEN** navigation, framework selection, content, and search remain available without horizontal page overflow

### Requirement: Project Pages compatibility

The application SHALL build a static site for the `/kuru/` project path with correct internal links, search assets, and direct page navigation.

#### Scenario: Production preview
- **WHEN** the built site is served at `/kuru/`
- **THEN** landing pages, nested reference pages, and local search load successfully

### Requirement: Tool-result projection reference

The curated documentation SHALL describe recognizable-secret projection for
successful and failed tool results, show the exact visible marker, enumerate the
finite detector categories and local heuristic floors, and state the known
false-positive and false-negative limits.

#### Scenario: Explain what reaches an actor
- **WHEN** the tools reference describes returned content or diagnostics
- **THEN** It MUST explain that the projection
  does not inspect credential stores or enumerate environment values, does not
  modify tool inputs, writes or prior history, and is not a byte-exact backup or a
  guarantee that arbitrary secrets are private.
- **AND** The inventory MUST include the
  documented Slack and GitLab prefixes, JWT header-shape requirement, URL-userinfo
  form, and bare `token`/`secret` assignment forms.

#### Scenario: User interprets a projected result

- **WHEN** a user sees `[REDACTED:recognized-secret]` in file, shell or MCP
  output
- **THEN** the tools reference explains which returned projection changed, which
  original data was preserved and why unknown or transformed secrets may remain
  visible

#### Scenario: User interprets an expanded projected result

- **WHEN** a user sees `[REDACTED:recognized-secret]` for an added credential
  form in file, shell or MCP output
- **THEN** the tools reference explains the returned projection, recognized
  finite form, preserved original data and why unknown or transformed secrets
  may remain visible

### Requirement: Published release verification documentation

Maintainer documentation SHALL describe the same-run automated staged Windows
gate, its relationship to documentation deployment and final public release
promotion, and recovery by rerunning the existing Release workflow.

#### Scenario: Explain independent release checks
- **WHEN** a person follows the published release verification instructions
- **THEN** It SHALL
  state that the loopback fixture consumes the exact staged Windows ZIP without
  claiming an actual public download, and distinguish the separately invokable
  published-package verifier. Curated installation documentation SHALL describe
  the compiler-free binary verification path without exposing repository-only
  evidence.

#### Scenario: Maintainer recovers post-publication verification
- **WHEN** staged Windows acceptance, documentation build, or documentation deployment fails or is interrupted
- **THEN** the release guide directs the maintainer to rerun the failed work in the same Release run and explains that no public release is promoted until every dependency of the final publication job succeeds

#### Scenario: Visitor reads installation guidance
- **WHEN** a visitor selects the mise installation path
- **THEN** the guide accurately distinguishes pre-publication native acceptance of the exact staged ZIP from an actual public download while preserving the compiler-free installation instructions

### Requirement: MCP degradation reference

The curated documentation SHALL explain that MCP tools are discovered per configured server, failed servers are reported without hiding built-in or healthy-server tools, failed or ambiguously cancelled calls are not replayed, and recovery occurs only through a later explicit discovery.

#### Scenario: Explain partial MCP availability
- **WHEN** the user guide covers a server connection or discovery problem
- **THEN** It MUST explain that bounded stdio stderr is recognizable-secret projected and terminal escaped for human diagnostics only, while runtime status is fixed metadata, and MUST retain the documented finite-detector, process-authority, and no-sandbox limitations.

#### Scenario: User diagnoses one failed server

- **WHEN** a configured MCP server fails while another server remains healthy
- **THEN** the tools and protocol references explain which tools remain available, where the safe status and optional stderr diagnostic appear, and why Kuru neither replays the failed call nor claims arbitrary-secret or escaped-process containment

### Requirement: Honest memory maintenance documentation

The owning memory documentation SHALL explain automatic Dolt GC, mutation
receipt replacement and resolved candidate reclamation. It MUST state that Kuru
does not automatically expire conversations or notes, preserves reachable Dolt
revisions and unresolved candidates, continues to grow with retained history,
and does not provide secure erasure through GC.

#### Scenario: User reviews retention behavior

- **WHEN** a user reads either memory guide to understand storage growth or deletion
- **THEN** they can distinguish operational cleanup from user-history retention and find no automatic-expiry or secure-erasure claim.

### Requirement: Explicit project-purge boundary

Curated documentation SHALL explain the confirmed project-memory purge command,
that it removes the selected managed Dolt current store and revision history, and
that it does not promise secure physical erasure. It MUST distinguish retained
original/shared legacy SQLite, user exports/backups, engine cache, and other
projects, and state that selected-note forgetting retains historical revisions.

#### Scenario: User evaluates deletion scope
- **WHEN** a user reads memory controls before confirming a purge
- **THEN** they can distinguish managed project-history removal from retained
  shared/original copies and do not receive a secure-erasure or automatic-expiry
  promise.

### Requirement: Native search and paging reference

Curated documentation SHALL identify `grep`, `glob`, and `file_read` paging
as checked project-root tools, document their permission behavior, bounds,
binary handling, hidden and ignore defaults, and state that native search does
not need an installed `rg` executable. It SHALL define paging as one-based
logical UTF-8 text lines and explain returned continuation and omission fields.

#### Scenario: User pages a large text file
- **WHEN** a user reads the built-in-tools reference before using file_read
- **THEN** they can request a line offset and limit and use next_offset without
  inferring byte, Unicode-scalar, or external-tool semantics.

### Requirement: MCP catalog-control reference

Public configuration and tools documentation SHALL describe server enabled state, original-name allow and deny precedence, stale-cache status, explicit live recovery, environment-referenced static headers, and the distinction between catalog metadata, availability, workspace trust, and execution permission. It MUST state that header values stay in their configured environment variables and that OAuth, MCP resources, prompts, and sampling are outside this capability.

#### Scenario: User configures a controlled MCP catalog
- **WHEN** a user reads the MCP configuration and tools reference
- **THEN** they can configure a disabled or filtered server, interpret live/stale/degraded status, supply a static header by environment reference, and understand that a listed tool still requires a current route and permission

### Requirement: MCP OAuth and native credential reference

Kuru's configuration, tool and protocol references SHALL describe the negotiated MCP OAuth behavior and native credential requirements.

#### Scenario: Describe sign-in and token storage
- **WHEN** the documentation covers authorization for an HTTP MCP server
- **THEN** Curated configuration, tools and protocol documentation SHALL explain the MCP 2026-07-28 HTTP authorization contract as applied to Kuru's existing negotiated transport: OAuth discovery, configured/CIMD/deprecated-compatibility-DCR registration order, DCR native application type, PKCE, RFC 9207 issuer validation, authoritative initial and step-up scope selection, resource binding, browser and advertised device login, same-host or forwarded loopback requirements for no-browser use, refresh behavior, native credential-store prerequisites, per-alias status and logout.
- **AND** It MUST avoid claiming full MCP 2026 wire-protocol support; state that Kuru stores only its own MCP credentials, has no plaintext or session-only fallback, keeps OpenAI and static-authorization routes separate, limits non-authorization static headers to protected resource requests, does not replay ambiguous tool or rotating-refresh requests, and deletes local credentials while reporting advertised remote revocation separately and without promising it occurred when absent or failed.

#### Scenario: User prepares a headless MCP login
- **WHEN** a user reads the MCP authorization guide from a host without a usable local browser
- **THEN** they can determine whether loopback forwarding is required, how to select an advertised device flow, what native credential facility is required and how cancellation affects stored state

#### Scenario: User interprets logout
- **WHEN** logout reports local deletion together with no advertised revocation endpoint or a remote refusal
- **THEN** the documentation explains that Kuru's credential is gone without claiming the remote authorization grant was revoked

### Requirement: Accurate shell-support installation guidance

Installation documentation SHALL name the supported completion shells, stable Unix `share/man/man1/kuru.1` location, direct-install versioned support directory, and stock-shell activation commands using the fixed installed executable's pure generator rather than a profile path pinned to one versioned support directory, without modifying a user's profile automatically.

#### Scenario: Choose shell support during installation
- **WHEN** a person follows installation guidance for a supported shell
- **THEN** It SHALL show one-time MANPATH setup for ordinary `man kuru`, distinguish shipped assets from activated completions, say that a running shell needs a reload after a settled update, and avoid promising synchronized activation during an unresolved replacement.
- **AND** Older already-published updaters can upgrade the compatible core binary but cannot retroactively install a new support envelope; rerunning the current verified installer or using the new binary's pure output commands SHALL provide a concrete repair path. Homebrew tap/formula installation SHALL be documented only when the separate P24b integration is actually delivered.

#### Scenario: Direct installer completed
- **WHEN** a user has installed Kuru into an explicit directory
- **THEN** the docs show how each stock shell and Unix man use pure output from the fixed installed executable, and separately where the exact versioned files live, without assuming an edited profile or leaving a persistent path pinned to an obsolete version.

#### Scenario: Legacy updater completed
- **WHEN** an older client upgraded only the unchanged executable archive
- **THEN** the docs show how to rerun the current installer to obtain managed support or generate and place matching user-managed shell/man bytes with the newly installed binary, without claiming that the older updater installed them.

#### Scenario: Update across a release size change
- **WHEN** a user with a direct installation through v0.13.1 wants a core above the old 128 MiB download or expansion limit
- **THEN** both installation guides SHALL show the verified v0.14.0 intermediate command, the final target command and the current bootstrap alternative for the same installation directory.
- **AND** package-manager installations SHALL retain their manager-specific upgrade instructions.

### Requirement: Lifecycle-hook documentation states authority and settlement limits

User documentation SHALL describe every hook event, declaration order, typed input/output, supported decision, bound, trust requirement, permission revalidation, annotation visibility, failure and cancellation behavior, and platform support.

#### Scenario: Describe the lifetime of a hook
- **WHEN** the reference explains how hooks run and what a response can change
- **THEN** It SHALL state that hook commands have process authority and are not an OS sandbox; pre hooks cannot override denies or roots; post hooks cannot change settled effects, answers, usage, or records; speaker hooks cannot substitute a peer; annotations may be omitted by context fitting; and no generic plugin runtime is provided.

#### Scenario: User evaluates a repository hook

- **WHEN** a user reviews the hook configuration and workspace-trust documentation
- **THEN** they can determine which command will run, at which event, with what data and limits, which final checks still apply, and how denial, failure, cancellation, or annotation omission appears

### Requirement: Doctor and local-data guidance

Curated public documentation SHALL explain `kuru doctor`'s local scope, separate authentication routes, fixed report/exit meanings, and limits.

#### Scenario: Diagnose local state
- **WHEN** a person uses the guide to inspect installation or storage health
- **THEN** It SHALL provide actionable troubleshooting, FAQ, data-location and privacy, bundled-download-size, and threat-model guidance matching current behavior.
- **AND** It MUST describe data as non-expiring unless explicitly removed, distinguish selected-note forgetting from project purge and secure erasure, identify the bundled engine as target-dependent and included in the application, and state that shell commands have process authority and are not an operating-system sandbox.
- **AND** It MUST NOT promise recovery commands or integrity guarantees the implementation does not provide.

#### Scenario: User interprets a doctor result
- **WHEN** a user follows a doctor status or exit code to troubleshooting guidance
- **THEN** the relevant page explains what was checked, what remained unverified, and an available safe next step without implying network access, repair, or authority activation

#### Scenario: User evaluates data location and retention
- **WHEN** a user reads the data and privacy guidance
- **THEN** they can locate current project data and distinguish ordinary retention, selected-note forgetting, project purge, backups, and the limits of secure deletion

#### Scenario: User evaluates installation size and shell authority
- **WHEN** a user reads installation or threat-model guidance
- **THEN** they understand that a target-specific compressed engine archive is included in the app download, that its size is not the full installer size, and that explicit shell execution is process authority rather than a sandbox

### Requirement: Explain optional online doctor checks

The command, configuration, troubleshooting and FAQ guidance SHALL describe the explicit option, route approval, credential handling, update source and limitations of online evidence.

#### Scenario: Interpret a diagnostic result
- **WHEN** a person compares plain and online reports
- **THEN** they can tell which requests occurred, what each check proves and which action they can take, without assuming a model completion or repair.

### Requirement: Scope of memory protection
The CLI, memory, privacy and threat-model references SHALL explain opt-in sealing, recovery, backup handling and the exact storage boundary. They MUST distinguish protected project content from readable metadata, retained plaintext copies and separate state. They SHALL avoid guarantees of secure erasure or protection against processes running as the same user.

#### Scenario: Backup transfer
- **WHEN** a person moves a sealed backup to a different machine
- **THEN** the documentation identifies the recovery key they need, how to provide it and how remapping affects the project and key identity

### Requirement: Local keyboard reference filter
The commands reference SHALL let readers find terminal keys and slash commands by key, command name or action on the page. It MUST retain the complete reference for static readers.

#### Scenario: Narrow and recover
- **WHEN** a reader types a shortcut, command or description and then clears the filter
- **THEN** matching entries and an explicit empty state for no matches appear locally, clearing restores the complete reference, and the site-wide search remains independent

### Requirement: In-place installation choices
The installation guide SHALL offer keyboard and pointer selection of the documented release installation methods. Each choice MUST show its own prerequisites and copyable commands while preserving direct access to the full instructions.

#### Scenario: Change method
- **WHEN** a reader changes from one installer to another
- **THEN** the selection, summary, copy target and instructions link agree with the chosen method without leaving the page

#### Scenario: Read without scripts
- **WHEN** a reader visits an installation section directly without running client scripts
- **THEN** the full instructions and commands for that method remain available at the existing heading

### Requirement: Live first conversation

The homepage and README SHALL lead into one getting-started path at the established first-conversation route. The guide MUST take a new reader through installation, sign-in, a self-contained live prompt, reply inspection and returning to the session. The credential-free demo MUST remain available as an explicit offline check.

#### Scenario: Start with the built-in defaults

- **WHEN** a reader with a ChatGPT subscription follows the default route in a fresh project
- **THEN** the guide uses native Kuru login and a plain launch without requiring config, model selection, tools or special project files
- **AND** it distinguishes terminal commands from input inside Kuru and explains what to expect from live requests and local history

#### Scenario: Explore offline

- **WHEN** a reader explicitly wants a check without credentials
- **THEN** they can exercise the interface without a live call and learn why the demo cannot answer a project question

### Requirement: Linked documentation examples

The site SHALL offer keyboard and pointer controls for installation method, provider and configuration scope where applicable. Selections MUST independently update the relevant examples and copy targets across guide navigation in a tab. Only documentation preferences may be stored. Readers MUST be able to inspect the current choices and restore the defaults.

#### Scenario: Follow another provider

- **WHEN** a reader selects npm and Anthropic, navigates to session examples and chooses local settings
- **THEN** the installation and update commands use npm, the provider guidance names the environment variable and model discovery, and the unsaved launch, resume and scripted commands retain the explicit provider and model
- **AND** the scope guidance identifies the untracked project-root file and shows the selected provider's settings without asking for credentials

#### Scenario: Choose a valid scope

- **WHEN** a reader switches among user, project and local configuration
- **THEN** the path, instructions, applicable trust and sharing guidance and supported save commands reflect the chosen scope
- **AND** guidance for settings with more limited scope never offers an invalid target

#### Scenario: Read without stored preferences

- **WHEN** a reader opens a direct link, disables scripts or blocks browser storage
- **THEN** the relevant instructions remain available and usable, including the prerequisites for named Chat Completions connections
- **AND** static output, search and machine-readable guides retain the essential alternatives
