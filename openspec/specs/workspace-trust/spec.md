# workspace-trust Specification

## Purpose
Require explicit approval before automatically discovered workspace configuration
activates process, filesystem, memory-engine or provider authority. Preserve a
reviewable immutable configuration, exact-root approval identity, private grant
storage and side-effect-free inspection without claiming process sandboxing.

## Requirements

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

### Requirement: Exact-root private approval state

Kuru SHALL bind persistent workspace approval to the normalized canonical root
path, current native directory identity, complete manifest schema and digest,
and sorted claim digests.

#### Scenario: Read or change a workspace grant
- **WHEN** the trust service checks or records a decision for a project directory
- **THEN** The complete manifest digest MUST also bind every
  contributing automatic configuration or instruction source's full path identity
  through an unambiguous private encoding or digest, never its truncated display
  label. Authority-neutral configuration edits at the same source path MUST NOT
  invalidate approval.
- **AND** Adding, removing, reordering, changing or replacing an
  automatic instruction source MUST invalidate approval. Only an explicit `trust
  approve` action or the full-manifest persistent TUI choice MAY create or update
  persistent approval; the stored claim digests are audit data and MUST NOT act as
  partial grants.
- **AND** A matching complete approval MAY satisfy a command's applicable
  claim subset, but any authority addition, removal or value change MUST
  invalidate the entire stored approval. Approval state MUST be checked, private,
  bounded, strict-schema and atomically updated in the private data directory
  separate from Dolt.
- **AND** Native file tools and automatic workspace configuration and
  prompt capture MUST exclude the private data directory. Approval state MUST NOT
  retain raw configuration values, instruction contents or redacted display strings. Approvals MUST NOT inherit to parent or child roots.
- **AND** Invalid, unsafe,
  replaced, oversized, linked or uncertain approval state MUST fail closed before
  authority activation.

#### Scenario: Changed authority or root identity
- **WHEN** an authority claim changes, the normalized root changes, or the root
  object at the same path is replaced
- **THEN** the stored approval does not match and activation requires a new
  explicit approval.

#### Scenario: Changed instruction source
- **WHEN** an automatic instruction source is added, removed, reordered,
  replaced or changed after approval
- **THEN** the complete stored approval is stale even if all configuration
  authority is unchanged.

#### Scenario: Authority-neutral configuration change
- **WHEN** only an ordinary setting changes while the exact root identity and
  canonical authority manifest remain unchanged
- **THEN** the matching approval remains valid.

#### Scenario: Subset command after approval
- **WHEN** a complete current-manifest approval matches and a command needs only
  a subset of its claims
- **THEN** that command may use its subset without creating a narrower record
  or treating individual claim digests as grants.

#### Scenario: Private state beneath the workspace
- **WHEN** the workspace contains private Kuru data, including a path that could otherwise supply an automatic configuration or prompt source
- **THEN** Kuru omits the private data path from native file operations and automatic source capture. Persistent approval remains bound to the selected workspace.

### Requirement: Command-specific workspace preflight

Before activation, Kuru SHALL resolve the applicable subset of the workspace
authority manifest against a matching complete approval or an explicit
one-invocation grant; a noninteractive command MUST fail promptly rather than
wait for input.

#### Scenario: Evaluate workspace authority for a command
- **WHEN** a command is about to use automatically discovered configuration
- **THEN** `--trust-workspace-once` SHALL authorize only the invoking
  command's applicable subset and MUST NOT write, broaden or persist approval. `trust status` SHALL inspect any existing checked record and an absent-record
  `trust revoke` SHALL be a no-op; neither may create trust state, directory, lock
  or record. Only explicit persistent approval may create state.
- **AND** `config` SHALL
  inspect without activation, MemoryStore opening, memory migration, provisioning
  or a writer lease and SHALL truthfully omit saved project preferences when no
  safe already-live attach-only API exists.
- **AND** `login` and `logout` SHALL use only
  their fixed ChatGPT route, `auth` SHALL gate any Responses environment check,
  memory and `undo-dream` commands SHALL gate configured memory paths without
  constructing a provider or reading provider credentials, and full runtime
  commands SHALL gate every applicable instruction, memory, provider, write,
  shell, MCP and external-agent claim.
- **AND** Catalog and direct-tool commands SHALL gate
  their applicable configuration claims without consuming instruction authority
  when they do not construct prompts.

#### Scenario: Unapproved automatic instruction
- **WHEN** an automatic instruction source exists and a user invokes `run`
  without matching approval or a one-invocation grant
- **THEN** Kuru constructs no provider or runtime and injects no instruction
  bytes.

#### Scenario: Non-prompt inspection
- **WHEN** automatic instruction sources exist and the user invokes fixed
  authentication, configuration, trust, memory, catalog or direct-tool
  inspection that does not construct a runtime
- **THEN** instruction authority is not part of that command's applicable
  subset and no instruction reaches a provider.

#### Scenario: Unapproved configured transport
- **WHEN** an automatic ancestor contributes a stdio or HTTP MCP claim and a
  user invokes `tools` without matching approval or a one-invocation grant
- **THEN** no child process is spawned, no socket is opened, and the command
  reports a bounded redacted manifest with an explicit remedy.

#### Scenario: Unapproved Responses route
- **WHEN** an automatic ancestor contributes an active Responses provider tuple
  and approval is absent
- **THEN** Kuru does not read the selected environment variable or send a
  request to its configured API base.

#### Scenario: Inspection without a memory store
- **WHEN** the user invokes `config` against an unapproved workspace or an
  absent data directory
- **THEN** Kuru prints parseable snapshot TOML and a bounded saved-preferences
  omission notice without creating a memory, provisioning Dolt, or acquiring a
  writer lease.

#### Scenario: Undo without provider activation
- **WHEN** the user invokes `undo-dream` with an ancestor Responses route and
  only the applicable configured-memory claim is approved
- **THEN** Kuru performs no provider construction, API-key environment read, or
  provider request.

### Requirement: Redacted reviewable trust flow

Kuru SHALL provide `trust status`, `trust approve`, `trust revoke`, and
`--trust-workspace-once`.

#### Scenario: Request a workspace decision
- **WHEN** Kuru needs to present authority for review
- **THEN** Status and approval output MUST show the normalized
  root, contributing automatic configuration and instruction sources and bounded
  escaped claims without printing instruction contents, MCP arguments or
  environment values, credential values, unescaped controls or URL queries. The
  instruction claim MUST preserve and expose source order safely.
- **AND** The interactive
  TUI SHALL resolve trust before entering the alternate screen and offer one-time
  continuation, full-manifest persistent approval or cancellation. Revocation
  SHALL only remove authority and require no confirmation.
- **AND** All configuration and
  preflight diagnostics MUST use bounded escaped source labels, coarse
  read/parse/type/validation categories, and only parser-provided positions; they
  MUST NOT render raw error chains, parser excerpts, values or terminal controls.

#### Scenario: Safe ordered instruction review
- **WHEN** trust status or approval reviews multiple automatic instruction sources
- **THEN** it shows bounded source labels in precedence order and a fixed claim
  description without printing their contents.

#### Scenario: Interactive refusal
- **WHEN** the pre-TUI trust choice is refused or receives EOF
- **THEN** no approval is persisted and no memory, provider, tool, configured
  endpoint or instruction is activated.

#### Scenario: Read-only absent state
- **WHEN** `trust status` or `trust revoke` is run for a workspace with no
  approval record
- **THEN** it reports unapproved or no-op without creating a trust directory,
  lock or record.

### Requirement: Retained-root launch revalidation

Kuru SHALL retain and revalidate the canonical workspace directory after parsing
and before approval or activation.

#### Scenario: Launch from a reviewed directory
- **WHEN** a configured process is about to use the retained workspace root
- **THEN** The TUI SHALL pass that retained capability
  through `Harness` and `ToolHost` to configured shell and stdio-MCP launches;
  those paths MUST use and revalidate the original guard and MUST NOT replace it
  with an independently reopened workspace guard after approval. Capability-root
  opens remain permitted when bracketed by original-guard revalidation.
- **AND** It SHALL
  revalidate that retained directory
  immediately before shell and stdio MCP launches that use the workspace pathname
  as their child working directory, and fail closed on an observed replacement. Kuru SHALL NOT claim this check atomically binds a Unix child cwd to the held
  directory or provides an OS sandbox.

#### Scenario: Workspace replacement before spawn
- **WHEN** the workspace pathname is replaced after preflight and before a
  configured cwd-based shell or stdio MCP launch
- **THEN** revalidation rejects the launch without starting the configured child.

### Requirement: Reviewed automatic permission authority

Every effective permission rule supplied by automatic ancestor configuration SHALL be included with final-leaf provenance in the immutable exact-root authority manifest before its affected tool or protocol authority activates.

#### Scenario: Apply permission rules from a workspace
- **WHEN** an automatically loaded configuration can grant or deny a tool action
- **THEN** Approval of that workspace manifest SHALL authorize use of the reviewed configuration, but SHALL NOT itself create a tool grant or override a matching permission deny. Invocation-only trust SHALL remain scoped to that command's applicable claims, and changing the reviewed manifest SHALL invalidate always grants bound to the former authority context.

#### Scenario: Repo rule cannot activate before review
- **WHEN** an automatic ancestor adds an allow or ask rule affecting a tool invocation without matching workspace trust
- **THEN** Kuru may show a bounded redacted claim but does not construct or execute that configured authority before applicable review.

#### Scenario: Trust is not tool approval
- **WHEN** a workspace manifest is approved but an invocation's effective decision is ask or deny
- **THEN** ask still needs a valid foreground/grant decision and deny still performs no effect.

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

### Requirement: Imported instruction authority is captured before review

Kuru SHALL derive the applicable project-instruction claim from the rendered encounter order of all active `AGENTS.md`, `CLAUDE.md` and imported sources, binding each full path digest, checked containing-directory and file identity, and exact captured bytes.

#### Scenario: Capture the repository instructions
- **WHEN** automatic instruction discovery reaches an instruction file or Markdown import
- **THEN** An omitted over-cap source SHALL NOT activate prompt authority; a subsequently fitting or changed source SHALL produce a newly reviewed manifest. Kuru SHALL inject only the captured projection after the complete applicable workspace manifest passes the existing exact-root once or persistent approval preflight.
- **AND** It MUST NOT reopen an instruction source after that review to build the same invocation's prompt.

#### Scenario: Imported bytes change after approval
- **WHEN** an imported source changes after approval but before dispatch in the current invocation
- **THEN** the current invocation uses only its captured reviewed bytes, and a new snapshot sees a different manifest requiring fresh review before the changed bytes can activate.

#### Scenario: Explicit local override does not bless import
- **WHEN** a user-owned local config overrides a repository setting and a repository `CLAUDE.md` imports another instruction file
- **THEN** the effective override keeps user provenance while the imported prompt bytes remain a separate repository-origin claim requiring workspace review.

### Requirement: Review newly encountered instruction authority before continuation

Kuru SHALL derive a new complete, exact-root authority manifest from the existing immutable configuration snapshot and the exact checked nested instruction bytes captured for an authorized target.

#### Scenario: Review a newly reached source
- **WHEN** an actor reaches an authorized path with additional instruction authority
- **THEN** A matching stored approval for that complete manifest or a fresh applicable one-invocation grant SHALL be required before new bytes activate.
- **AND** During an interactive turn, Kuru SHALL offer the existing in-process once, persistent full-manifest, and deny choices before continuing; refusal or a closed review surface SHALL leave the new bytes inactive and prevent the pending target's effect or result exposure.
- **AND** A headless turn without a matching approval or explicit applicable one-invocation grant SHALL return a bounded trust-required result with a concrete review remedy and no unreviewed instruction injection. Tool permission approval and workspace trust SHALL remain separate decisions.
- **AND** A persistent nested approval SHALL preserve root-only startup approval, bind the exact active nested source set and complete extended manifest, and be removed by ordinary `trust revoke` without scanning unrelated project paths at startup.

#### Scenario: Interactive new nested claim
- **WHEN** an authorized actor read first reaches a nested source absent from the currently approved manifest
- **THEN** the foreground review shows the changed complete manifest without source contents and no target result or next provider request is released until the user grants applicable trust.

#### Scenario: Denied trust or closed review
- **WHEN** the user refuses nested instruction trust or the foreground channel closes
- **THEN** Kuru neither activates the new source nor executes a pending mutation or exposes the pending read result.

#### Scenario: Headless path discovery
- **WHEN** a headless actor call reaches an unapproved nested source
- **THEN** Kuru returns a bounded trust-required diagnostic and leaves the source and target result inactive, without waiting for interactive input.

#### Scenario: Persistent nested approval on another launch
- **WHEN** the user persistently approves one path-qualified complete nested manifest and starts a later turn at the same root
- **THEN** the root-only preflight remains valid, only a call entering that checked path set can use the nested approval, and changed source bytes or identity require fresh review.

#### Scenario: Revocation and concurrent approval
- **WHEN** `trust revoke` removes an existing workspace record while another session is reviewing a nested persistent choice against that record
- **THEN** the stale reviewer cannot silently recreate the revoked approval or drop another session's newer grant; it must review the current state again.

#### Scenario: Permission denial precedes discovery
- **WHEN** tool permission denies a target beneath a nested instruction directory
- **THEN** that target does not cause the nested source to be captured, reviewed, or activated.

### Requirement: Progressive project prompt sources retain complete trust binding

Automatic project skill metadata and effective custom-command bytes SHALL contribute typed source-bound claims to the initial exact-root manifest.

#### Scenario: Discover or select project prompts
- **WHEN** a project supplies skill metadata, custom commands or selected skill content
- **THEN** Selected project skill body/reference bytes SHALL contribute typed claims only to a complete supplemental manifest, without changing the approved base. The existing once/persist/deny flow and private v2 root record SHALL govern each new effective supplemental source set, and persistent publication MUST compare the exact pre-review generation under the root lock.
- **AND** Revocation or base reapproval during review MUST invalidate a pending publication. User-config entries remain caller authority and MUST NOT bless unrelated repository instructions, hooks, MCPs or tools.

#### Scenario: Later skill body cannot borrow metadata approval
- **WHEN** a project skill's metadata is approved at startup but its body is selected later
- **THEN** the metadata approval alone does not authorize the body's prompt bytes or any reference, and the complete supplemental manifest is reviewed before exposure.

#### Scenario: Revoked approval while waiting
- **WHEN** a persistent skill review starts against one approval generation and that root approval is revoked or replaced before publication
- **THEN** publication fails without restoring the old base or selected material.

### Requirement: Hook authority joins exact-root review

Every effective lifecycle-hook command, argument, event, matcher, order, and execution bound supplied by automatic repository configuration SHALL be captured with final-leaf provenance in the immutable exact-root workspace authority manifest.

#### Scenario: Review commands that can run as hooks
- **WHEN** the project supplies or changes a lifecycle hook
- **THEN** Hook processes MUST NOT start and hook payloads MUST NOT be disclosed until applicable workspace approval or a command-scoped one-invocation grant succeeds.
- **AND** Local and managed hook configuration SHALL retain their existing provenance and constraint semantics.
- **AND** No hook result MAY widen the reviewed manifest, tool roots, permission rules, provider route, or mode policy.
- **AND** A changed retained workspace or changed effective hook authority MUST fail before the next hook launch.

#### Scenario: Changed repository hook command

- **WHEN** an approved repository changes a hook executable, argument, event assignment, order, matcher, or bound
- **THEN** the previous approval is stale and Kuru starts no hook, provider, or tool effect until the new applicable authority is reviewed

#### Scenario: Hook output requests more authority

- **WHEN** an approved pre-tool hook rewrites a call outside the existing tool root or into an explicit permission deny
- **THEN** final validation rejects the operation without treating hook approval as a tool grant

### Requirement: Reviewed conversation profiles

Kuru SHALL bound and validate named Markdown conversation profiles before selection. A project source SHALL require exact workspace trust bound to its captured identity and contents. An invalid source SHALL be omitted with a safe reason. A file SHALL neither select itself nor override `default`.

#### Scenario: A repository shadows a personal name

- **WHEN** the same name exists in both catalogs
- **THEN** the reviewed project entry has precedence and an unreviewed project entry cannot enter an actor request.

#### Scenario: Invalid or oversized profile

- **WHEN** a source fails a content or size check
- **THEN** the profile is unavailable and the diagnostic identifies the failed check without copying its content.

### Requirement: External agent header authority

An automatic endpoint or static header reference SHALL require approval of the complete effective agent route before activation. The permission service MUST bind the alias, endpoint and header references to the immutable configuration and require fresh approval when their authority changes.

#### Scenario: Combined layers

- **WHEN** an endpoint comes from one layer and a header reference from another automatic layer
- **THEN** trust review binds both and describes the authority without resolving the value
- **AND** a changed reference invalidates the earlier trust and permission evidence

#### Scenario: Alias permission refusal

- **WHEN** the reviewed call is denied or unattended approval is required
- **THEN** no card or message request is sent and no credential is resolved.

### Requirement: Language server process authority

Kuru SHALL include each effective language server command authority in applicable exact-root workspace reviews and recheck the retained directory at launch. Ordinary read-only inspection of unrelated settings SHALL remain independent of this authority.

#### Scenario: A project changes the configured server

- **WHEN** a workspace changes its language server command or arguments after review
- **THEN** prior approval cannot authorize the changed server and no such process starts before renewed trust

#### Scenario: Explicit server and automatically discovered project

- **WHEN** a language command comes from user configuration, a local override, a managed setting or an explicit flag
- **THEN** the effective command, arguments and extension ownership require review for this exact workspace before use by a catalog, direct tool, turn or automatic edit observation

### Requirement: Repository references require review before lookup

The workspace manifest MUST distinguish a repository model or effort reference from legacy literal configuration. Parsing and pure configuration inspection MUST perform no configured variable lookup. Review MUST NOT resolve a repository variable. Kuru MUST reject repository interpolation in authority-bearing targets and preserve the separate late binding of credential names.

#### Scenario: A repository selects a model from a variable
- **WHEN** a project layer introduces or changes the spelling of a model or effort reference
- **THEN** earlier approval does not authorize lookup and review identifies the source and written reference

#### Scenario: An environment change could redirect execution
- **WHEN** a repository executable, argument, path, OAuth setting, MCP environment value or endpoint contains a reference
- **THEN** Kuru refuses that value without looking up the variable or starting the configured operation

#### Scenario: A personally configured server also needs checkout approval
- **WHEN** a caller-supplied variable contributes to a language server or another target covered by a workspace claim
- **THEN** a separate step binds the selected value to the reviewed claim by digest and keeps the written reference for display
- **AND** changing the target invalidates the previous approval while supplemental views reuse the captured value

#### Scenario: A credential rotates
- **WHEN** the value of a named credential variable changes without any change to the configured name
- **THEN** the existing authority claim still identifies that name and contains no credential value

### Requirement: Independent user prompt origin

User standing instructions, skills and custom commands MUST come from a configuration root selected independently of project inputs. Kuru SHALL withhold user authority from unresolved, workspace-controlled or private-state sources after path resolution and provide visible omission notices. Independent user instructions MUST NOT participate in project claims, source deduplication or project capture budgets. They MUST NOT grant permissions or select policy.

#### Scenario: Standing guidance changes
- **WHEN** a person changes only independently established user guidance
- **THEN** the workspace manifest and saved grant remain valid, and subsequent project changes still require review.

#### Scenario: Overlapping source
- **WHEN** the configuration directory lies within the workspace or a user instruction targets the workspace or private Kuru state
- **THEN** ambiguous content is omitted visibly from user authority, and any independently discovered repository material still goes through project review.

### Requirement: Inert workspace package expectations

A workspace SHALL be able to declare a bounded set of expected package names and exact content digests. Each automatic expectation SHALL enter the manifest for review and identify missing content. A declaration MUST NOT initiate a fetch, install, activation, process launch or permission grant.

#### Scenario: A checkout expects a missing package

- **WHEN** an automatic layer declares an unavailable digest
- **THEN** the review identifies the missing package and digest
- **AND** changing the expectation invalidates the stored approval

### Requirement: Approve a named destination before use

An automatic repository contribution to a selected API connection SHALL put the effective tuple and its supplying origins under exact-root workspace trust. Kuru MUST require applicable approval before activating the selected target, looking up credentials or making a request. A route absent from the invocation MUST NOT cause a credential lookup or connection.

#### Scenario: Override a single field

- **WHEN** a project overrides only the selected section's endpoint or credential variable
- **THEN** the provider operation requires review and a later change invalidates the previous grant
- **AND** an unrelated inactive section cannot redirect the request.

#### Scenario: Bind a mixed target privately

- **WHEN** a caller's reference supplies the target and the project supplies another field
- **THEN** workspace approval binds that target by digest without displaying its value
- **AND** changing the referenced target requires new review.

#### Scenario: Leave dormant variables alone

- **WHEN** the selected provider has an approved target and an unrelated provider contains a syntactically valid reference to an absent variable
- **THEN** the selected route can run without resolving that reference
- **AND** selecting the affected route requires a usable value before sending anything.

### Requirement: Review a configured Chat Completions destination

Kuru SHALL require the existing workspace review when an automatic project source contributes to the selected Chat Completions route. The approved authority MUST bind the selected connection, protocol, endpoint and optional credential variable to their sources. Approval for another provider or protocol MUST NOT authorize access. Local status SHALL reveal only fixed diagnostic facts.

#### Scenario: A project selects an unkeyed endpoint
- **WHEN** a project chooses a Chat Completions endpoint without an API-key variable
- **THEN** Kuru withholds discovery and inference until authorized
- **AND** editing the reviewed endpoint invalidates prior workspace approval

#### Scenario: Inspect a configured key
- **WHEN** an automatic source chooses the credential variable or endpoint of a named connection
- **THEN** unapproved inspection withholds its environment values
- **AND** after approval local diagnosis distinguishes absent, present and unnecessary key material without sending a request or printing the configured name, endpoint, variable or value

#### Scenario: Reuse private context
- **WHEN** a user switches from Responses to Chat Completions at the same base URL
- **THEN** approval to send private context to one protocol does not authorize the other
- **AND** failures on the selected route leave other routes and subscription credentials untouched

### Requirement: Approve the complete ordered API key pool

Workspace approval for a configured pool SHALL bind every configured variable name and its order, the selected provider, protocol, endpoint and supplying origins. The application MUST defer credential lookup to the authorized connection, keep inactive variables dormant and preserve fixed account actions.

#### Scenario: An automatic source changes a later credential

- **WHEN** a project adds, removes, replaces or reorders a reserve variable
- **THEN** previous approval no longer applies even when the first name and endpoint stay identical
- **AND** no credential is read or request sent under that old approval

#### Scenario: Replace key material

- **WHEN** the person rotates a configured value outside Kuru
- **THEN** the value cannot change or enter the manifest and the next operation resolves it through the reviewed name

### Requirement: Review a repository contribution to provider assignments

Kuru MUST bind the affected participant selections and the provider connections they use to exact-root review when a repository contributes to either. A grant SHALL cover the specific configuration and target references, with redacted presentation. Reviewing a repository MUST NOT count as confirmation of a project recipient.

#### Scenario: Changing the selected service
- **WHEN** an automatic source assigns an actor or contributes a field to its connection
- **THEN** unapproved inference sends no request and the manifest identifies the routing authority
- **AND** editing the assignment, destination or a pool member invalidates the approval

#### Scenario: A command with no assigned actor
- **WHEN** a command only inspects the main connection or performs a fixed account operation
- **THEN** an unrelated assigned connection contributes no credential lookup or endpoint contact

### Requirement: Review the complete chain before activation

Kuru SHALL review repository contributions to the ordered chain and its effective connection settings under the existing provider routing authority. It MUST resolve referenced targets only after the applicable workspace decision. Validation of the resolved entries MUST finish before activating any provider in the chain.

#### Scenario: An indirect OpenAI destination
- **WHEN** an approved variable reference resolves an alternate service to the OpenAI API in a Codex chain
- **THEN** Kuru names the invalid entry without exposing the expanded URL and sends no request, even to the first service

#### Scenario: A changed choice
- **WHEN** the checkout changes an ordered choice, model, credential declaration or connection
- **THEN** the old workspace grant cannot activate the new chain
- **AND** workspace approval cannot authorize sending existing project information to a new destination
