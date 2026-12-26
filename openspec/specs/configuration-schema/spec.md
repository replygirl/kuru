# configuration-schema Specification

## Purpose
Publish a versioned, strict structural contract for Kuru configuration while TOML parsing and native semantic validation remain authoritative.

## Requirements

### Requirement: Published versioned configuration schema

Kuru SHALL publish a versioned JSON Schema asset for the JSON-equivalent shape
of its supported TOML configuration through the existing documentation release
path. The documentation SHALL state that TOML parsing and `Config::validate`
remain authoritative for semantic validation, and that unsupported keys require
a newer Kuru version rather than silently changing authority.

#### Scenario: Supported configuration has a public schema contract
- **WHEN** a user or editor loads `configuration.v1.schema.json`
- **THEN** it SHALL describe the supported root, memory, and alias-keyed MCP and
external-agent configuration structures, including documented defaults and
integer bounds

### Requirement: Strict parser-schema parity

The published schema SHALL reject unknown root, nested memory, and per-MCP-entry
keys and SHALL accept the supported documented configuration examples after
TOML-to-JSON conversion.

#### Scenario: Check a configuration document
- **WHEN** an editor or Kuru evaluates a configuration against the published schema
- **THEN** Its supported key inventory and default values SHALL
  remain aligned with `Config` serialization and defaults; model and effort values
  SHALL remain open strings rather than catalog-derived enums.
- **AND** A parser rejection
  of an unknown key SHALL carry the documented forward-compatibility policy — that
  unknown keys are rejected, that a configuration needing a new key requires a
  newer Kuru version, and that authority never changes silently — without echoing
  the offending key, and an in-range key with an invalid value SHALL NOT borrow
  that message.

#### Scenario: Unknown authority field is rejected
- **WHEN** configuration contains an unknown root, memory, or MCP-entry key
- **THEN** both schema validation and Kuru's parser SHALL reject it, and the
  parser's message SHALL state the documented forward-compatibility policy

#### Scenario: Invalid numeric bound is rejected
- **WHEN** configuration supplies a startup timeout or configured fallback window
  outside its documented bounds
- **THEN** both schema validation and Kuru's semantic validation SHALL reject it
  without presenting it as a forward-compatibility rejection

#### Scenario: Cross-field rules retain native enforcement
- **WHEN** a configuration violates an MCP command-versus-URL exclusivity rule,
  endpoint restriction, or mode-dependent part-count rule
- **THEN** `Config::validate` SHALL reject it even when the JSON Schema alone
  cannot express the semantic relationship

### Requirement: Strict permission-rule schema parity

The published versioned configuration schema and native TOML parser SHALL accept a bounded `permissions` array whose entries have only action `allow`, `ask` or `deny`, a stable exact tool selector and an optional anchored project-relative file pattern.

#### Scenario: Validate a permission rule
- **WHEN** a configuration supplies a rule controlling tool access
- **THEN** They SHALL reject unknown rule keys, invalid actions/selectors, absolute or traversing patterns and an unsupported pattern grammar; documented examples SHALL validate in both. Existing config layering SHALL replace a lower-priority rule array with a higher-priority one rather than merging entries, and unknown configuration keys SHALL remain errors.

#### Scenario: Published rule example is accepted
- **WHEN** a documented native or MCP rule is parsed from TOML and the equivalent JSON is checked against the published schema
- **THEN** both accept the same shape without turning a tool selector into a free-form description match.

#### Scenario: Invalid rule is rejected on both paths
- **WHEN** a rule contains an unknown key, action or selector, or an absolute or traversing file pattern
- **THEN** schema validation and native parsing/validation reject it before tool activation.

#### Scenario: Higher-priority rule array replaces lower-priority entries
- **WHEN** layered configuration supplies a later `permissions` array
- **THEN** only that effective array participates in matching and workspace manifest derivation.

### Requirement: Bounded context configuration parity

P7 SHALL reuse the existing bounded `assumed_context_window_tokens` setting and add only an optional bounded `context_output_reserve_tokens` override for fitting.

#### Scenario: Check the context limits
- **WHEN** a configuration defines a context budget or compaction setting
- **THEN** The native configuration parser and published `configuration.v1.schema.json` SHALL accept the same supported fields, reject unknown keys and out-of-range values, and retain ordinary model and effort values as open strings.
- **AND** An override SHALL not grant tool authority or mutate the frozen provider route; an output reserve greater than the selected effective window SHALL cause a pre-dispatch fit refusal.

#### Scenario: Explicit window override
- **WHEN** a user configures a valid context window for an unfamiliar model
- **THEN** fit uses that explicit bound with its configured provenance and both parser and published schema accept the equivalent configuration.

#### Scenario: Invalid bound
- **WHEN** the window or reserve is outside documented bounds or uses an unsupported key
- **THEN** native validation and published schema both reject the configuration.

### Requirement: Native search selector schema parity

The published configuration schema and native parser SHALL recognize `grep`
and `glob` as exact native permission-selector names. They SHALL retain the
existing bounded optional native-file path-pattern grammar and reject unknown
native tool names.

#### Scenario: Search permission rule is published and parsed
- **WHEN** a configuration permits or denies `grep` or `glob` with an anchored
  project-relative pattern
- **THEN** both the JSON schema and native configuration validation accept the
  same rule shape and apply its normal matching semantics.

### Requirement: Managed configuration policy schema

Kuru SHALL accept a managed TOML document only from an explicitly provisioned absolute path outside the workspace.

#### Scenario: Validate an administrator policy
- **WHEN** Kuru or a configuration editor evaluates a managed policy document
- **THEN** It SHALL contain optional `defaults` using supported ordinary configuration keys and `constraints` using schema-valid configuration leaves as exact-value locks. Arrays and each named MCP alias table SHALL lock atomically; scalar external-agent endpoints SHALL lock by alias, and empty managed tables SHALL lock the whole empty table.
- **AND** Unknown keys, invalid types and contradictory managed values MUST fail before activation. Ordinary managed defaults SHALL be lower precedence than user and project preferences; constraints SHALL be checked against the final typed configuration after every override and MUST NOT be disabled by those layers.

#### Scenario: Locked shell policy
- **WHEN** a managed constraint locks `allow_shell` to false and a project, local file or CLI input sets it true
- **THEN** configuration fails before a shell or tool host is constructed, with a bounded diagnostic that identifies the constrained setting but not sensitive values.

#### Scenario: Managed ordinary default
- **WHEN** managed defaults select a model and the user selects another model without locking it
- **THEN** the user's model is effective.

#### Scenario: Locked permission array and budget
- **WHEN** managed constraints lock `permissions` and `max_tool_calls`, and a later layer changes either
- **THEN** Kuru rejects the final configuration before tool activation, even if the changed rule set or budget would otherwise be valid.

### Requirement: Typed invocation configuration overrides

Kuru SHALL accept repeatable `-c key=value` inputs for supported dotted configuration leaves. It SHALL parse values using TOML types, merge maps and replace arrays as ordinary layers do, reject unknown paths and invalid values with bounded diagnostics, and record the final writer of each effective leaf as command-line provenance. A dedicated CLI flag for the same leaf SHALL have final precedence.

#### Scenario: Nested typed override
- **WHEN** `-c memory.offline=true` and `-c max_rounds=4` are supplied
- **THEN** the final configuration contains boolean and integer values, and both leaves have command-line provenance.

#### Scenario: Invalid typed override
- **WHEN** an unknown key or a string value for an integer setting is supplied
- **THEN** Kuru rejects it before workspace authority activation without echoing the supplied value.

### Requirement: MCP catalog-control schema parity

The native parser and published configuration schema SHALL define the same bounded MCP enabled flag, original-tool-name allow and deny glob arrays, and HTTP static-header environment-reference map. Existing MCP configurations SHALL remain enabled by default. Both paths MUST reject unknown fields, invalid globs, invalid header or environment names, reserved protocol headers, excess entries, and static headers on a stdio transport.

#### Scenario: Bounded HTTP catalog controls are valid
- **WHEN** configuration declares an HTTP MCP alias with an explicit enabled value, valid allow and deny globs, and valid header-to-environment references within every bound
- **THEN** the native parser and published schema accept the same document and its effective projection contains references but no resolved header value

#### Scenario: Literal or reserved header declaration is invalid
- **WHEN** an MCP header declaration uses an invalid environment reference, a reserved MCP or HTTP framing header, exceeds a bound, or is attached to a stdio server
- **THEN** the native parser and published schema reject it without resolving or printing a secret value

### Requirement: MCP OAuth configuration has strict parser-schema parity

The native parser and published configuration schema SHALL define the same bounded optional OAuth table for HTTP MCP aliases, including explicit enablement, configured client identity, optional environment reference for a preregistered client secret, optional HTTPS Client ID Metadata Document identity and a bounded scope allowlist.

#### Scenario: Validate an HTTP server's login settings
- **WHEN** an MCP server declares OAuth configuration
- **THEN** A nonempty allowlist MUST constrain rather than override authoritative challenge scopes and MUST restrict protected-resource metadata fallback and later step-up unions; the default empty list adds no configuration ceiling.
- **AND** Both paths MUST reject unknown fields, literal client secrets or tokens, invalid or duplicate scopes, non-HTTPS metadata identities, mutually incompatible registration choices, OAuth on STDIO, and OAuth combined with static `Authorization` or `Proxy-Authorization` header references.
- **AND** Other validated static headers MAY remain configured for protected MCP resource requests but MUST NOT be forwarded to OAuth discovery, registration, authorization, device, token or revocation endpoints.
- **AND** OAuth configuration and its final-leaf provenance SHALL participate in the alias's reviewed workspace authority and catalog context without resolving a secret before trust preflight; a disabled alias MAY retain valid OAuth configuration but MUST NOT resolve its secret reference, discover authority or access the native store.

#### Scenario: Configured public client is valid
- **WHEN** an enabled HTTP MCP alias declares a bounded preregistered public client and OAuth scopes with no literal secret
- **THEN** the native parser and published schema accept the same shape and the authority projection identifies the registration fields without credential values

#### Scenario: Secret or incompatible flow is configured
- **WHEN** an alias contains a literal token/client secret, combines incompatible client-registration choices, requests OAuth on STDIO, combines OAuth with a static authorization header, or uses an unknown or over-limit field
- **THEN** parsing or semantic validation fails before connector construction and does not echo a supplied secret value

#### Scenario: OAuth alias retains a non-authorization resource header
- **WHEN** an HTTP OAuth alias maps a validated non-authorization header to a trusted environment reference
- **THEN** the parser and schema accept it for protected MCP resource requests while the connector withholds it from every OAuth authority endpoint

### Requirement: Lifecycle-hook schema parity

The native configuration parser and published `configuration.v1.schema.json` SHALL accept the same strict bounded hook tables for `pre_turn`, `post_turn`, `pre_tool`, `post_tool`, and `speaker_selected`. Arrays SHALL retain declaration order and follow existing layer replacement and managed-constraint semantics. Omitted `timeout_ms` and `max_total_ms` MUST remain distinguishable from explicit elapsed-time limits.

#### Scenario: Optional timing policy

- **WHEN** both timing fields are omitted
- **THEN** neither default inserts an elapsed-time limit and per-command silence applies
- **AND** explicit values including 5,000 and 120,000 milliseconds remain elapsed-time limits in effective configuration and reviewed authority

#### Scenario: Validated hook fields

- **WHEN** either path validates a hook entry
- **THEN** each entry SHALL contain only the documented command, argument, optional bound fields and, for tool events alone, an optional `matcher` table with a required `tool` glob and an optional exact MCP `alias`
- **AND** both paths MUST reject unknown events or fields, empty commands, invalid arguments, unsupported result options, malformed matchers, and values outside the documented count, byte, or duration bounds before hook activation
- **AND** native validation SHALL name the event and entry for an invalid matcher and reject an unconfigured MCP alias

#### Scenario: Documented hook chain is accepted

- **WHEN** a documented ordered pre-tool and post-tool chain is parsed from TOML and its JSON-equivalent is checked against the published schema
- **THEN** both accept the same entries, bounds, defaults, and declaration order

#### Scenario: Invalid hook authority is rejected

- **WHEN** a hook entry contains an unknown field, an empty command, or an out-of-range output limit
- **THEN** native validation and schema validation reject it before workspace review or process startup

#### Scenario: Unsupported hook matchers

- **WHEN** an entry uses an empty pattern, unsupported glob syntax or a matcher on a turn or speaker event
- **THEN** native and schema validation both reject it

### Requirement: Personal update notice preference

Kuru SHALL expose `[update] notice` as a boolean defaulting to false. Repository-origin automatic configuration MUST NOT enable it, even after trust or a later disabling override. User defaults, project-local overrides, explicit configuration and invocation assignments MAY enable it under existing managed constraints. The preference MUST NOT grant provider, tool or installation authority.

#### Scenario: Trusted repository requests network notice
- **WHEN** an automatic ancestor repository configuration enables update.notice
- **THEN** parsing refuses that personal preference before network or configured authority, even when the workspace is trusted

#### Scenario: Personal opt-in and managed constraint
- **WHEN** a user-authority layer enables the notice
- **THEN** ordinary immutable precedence applies and a managed false constraint cannot be bypassed

### Requirement: Strict layered presentation configuration

The parser and published schema SHALL describe the same `ui.theme` names,
including the automatic choice and syntactically valid user names, and
finite `ui.palette` roles with #RRGGBB values. Unknown UI fields, roles and
malformed values MUST fail bounded validation. Native resolution MUST reject
missing themes. Layer precedence, invocation overrides, leaf provenance and
managed constraints apply. Styling grants no authority and saves no preferences.

#### Scenario: Layered theme override

- **WHEN** ordinary files select one theme and an explicit local or typed invocation override selects another
- **THEN** the invocation uses the final theme with its correct provenance, while enforced managed constraints remain effective.

#### Scenario: Invalid presentation settings

- **WHEN** a selector, semantic role or RGB color is malformed
- **THEN** the schema and parser reject it. A valid user name with no matching file is diagnosed before presentation without revealing unrelated values.

### Requirement: Bounded memory-service retention configuration

The native parser and published configuration schema SHALL accept the legacy integer `memory.service_idle_timeout_secs` from 0 through 300 and SHALL default it to 30. The key MUST have no effect on owner lifetime, tools, providers or workspace authority. Invalid values MUST be rejected before configured memory startup.

#### Scenario: Idle preference boundaries
- **WHEN** an invocation selects zero, 30 or 300 through an existing configuration layer
- **THEN** both parser and schema accept the same bounded value, and all choices yield the same shutdown behavior. Negative, noninteger and greater-than-300 values are rejected.

### Requirement: MCP metadata client document path

Both native configuration and the published schema SHALL require a non-root HTTPS path for an MCP Client ID Metadata Document, subject to the existing 2048-byte OAuth client ID limit.

#### Scenario: Metadata URL lacks a document path
- **WHEN** a metadata identity specifies only a host, root path or query
- **THEN** the native parser and published schema reject the identity before authentication

### Requirement: MCP event cursor header ownership

The native parser and published schema SHALL reserve `Last-Event-ID` for the connector's request-scoped event cursor.

#### Scenario: Configured cursor header
- **WHEN** an alias maps any casing of this header to a static environment value
- **THEN** both validation paths reject it before a request is sent

### Requirement: Optional syntax palette roles

The native parser and published configuration schema SHALL accept comment,
keyword, string, number, type, function, variable, operator and punctuation
in `ui.palette` with the existing RGB validation and layering rules. Omitted
token roles MUST inherit existing theme colors. Unknown roles MUST continue
to fail validation.

#### Scenario: Customize one token

- **WHEN** a user sets only the string color
- **THEN** the syntax theme changes the string foreground alone and resolves all other colors from their existing roles.

### Requirement: Captured user palettes

Kuru SHALL capture a bounded catalog of checked user TOML theme files
from the user configuration directory. Each palette MAY inherit a built-in
base and override named roles. Unknown fields, malformed colors and
unreadable files MUST produce bounded diagnostics identifying the file
and failing entry when available. Workspace and private state files MUST
NOT be discovered or opened as palettes.

#### Scenario: Immutable named theme

- **WHEN** a user theme file changes after capture
- **THEN** selection and preview use the captured colors until a new invocation. Inline role overrides still take precedence.

#### Scenario: Unsupported file

- **WHEN** a user palette has an invalid entry or its file cannot be opened safely
- **THEN** Kuru identifies the offending source, refuses to use it and leaves the terminal restored.

### Requirement: Terminal notification preference

The published schema and native parser SHALL accept `ui.notifications`
values `desktop`, `bell` and `off`. The default SHALL be `desktop`. The
setting SHALL follow ordinary configuration precedence and MUST NOT affect
title ownership, focus handling or conversation data.

#### Scenario: Quieter settings

- **WHEN** a layer requests only the bell or silence
- **THEN** Kuru applies that preference after ordinary overrides and managed constraints. Malformed values fail validation.

### Requirement: Codex selections for individual parts

Kuru SHALL accept bounded Codex model and effort pairs by mode and active part name or stable identity. Parser and schema MUST agree. Remembered pairs use stable IDs and the existing project preference layer. Explicit local and invocation overrides retain precedence. All effective selections including mode defaults and interactive changes MUST respect managed model and effort constraints before activating a conflicting provider choice.

#### Scenario: Later layers and cleared effort
- **WHEN** user configuration, a remembered pair and explicit local configuration select the same participant
- **THEN** the explicit layer wins for that invocation and removing it reveals the remembered pair including any default effort.

#### Scenario: Name reuse and retirement
- **WHEN** an actor retires and a new actor takes its name
- **THEN** the remembered choice follows the old ID through retirement and restoration. An active name selector follows the new holder. An unmatched configured selector is reported and has no effect.

#### Scenario: Managed limits
- **WHEN** an applicable configured, remembered, declared or interactive pair conflicts with a managed model or effort
- **THEN** Kuru refuses the conflicting choice before provider use and preserves the prior saved and active selections.

### Requirement: Optional deliberation tier

The native parser and schema SHALL accept one closed optional Codex deliberation pair with a model and optional effort. The tier MUST obey managed limits, preserve unknown capabilities and leave other providers alone. Personal part choices and mode choices outrank the tier. The tier outranks project selection only for deliberation.

#### Scenario: Ordered resolution
- **WHEN** a person's per-part setting, a mode declaration, a tier and a project selection are all set
- **THEN** removal exposes each successive choice during deliberation. Speaking skips the tier even after a removal.

#### Scenario: A malformed or prohibited setting
- **WHEN** a tier contains an extra field, a positional array or an effective pair that conflicts with managed limits
- **THEN** Kuru rejects it before provider dispatch.

### Requirement: Served MCP selector parity

The parser and published schema SHALL accept `mcp_server` selectors for the implemented served tool names without a client alias, path or other fields. Unknown names and incompatible forms MUST be rejected.

#### Scenario: Outbound and inbound tools cannot alias

- **WHEN** a rule grants an external MCP client alias bearing the same tool name
- **THEN** it grants no authority to invoke a served tool and cannot be serialized as an inbound selector

### Requirement: Static external agent header references

The published configuration schema and parser SHALL support bounded `external_agent_headers` entries mapping each configured agent alias to HTTP field names and portable environment variable names. Existing `external_agents` URL strings remain valid.

#### Scenario: Invalid routes and names

- **WHEN** an alias is absent, a credentialed route is insecure, or a header is invalid, reserved or duplicated ignoring case
- **THEN** the parser refuses configuration without echoing a field value

#### Scenario: Secret-free configuration

- **WHEN** a valid route is inspected or projected
- **THEN** no resolved environment value appears in configuration or approval output.

### Requirement: Resource and prompt permission selectors

The parser and published schema SHALL accept distinct MCP resource and prompt selectors with a server alias and respectively a URI pattern or an exact original prompt name. Only resource patterns expand `*`. They SHALL use the ordinary permission precedence and default to allow on a trusted enabled server when no rule applies.

#### Scenario: Exact alias and kind

- **WHEN** a resource rule covers a URI prefix and a prompt rule names a prompt
- **THEN** the evaluator applies each rule only to the matching kind, alias and original identity, with deny winning over ask and allow

#### Scenario: Invalid selector

- **WHEN** an alias or identity is missing, empty or mixed with fields for another kind
- **THEN** the parser and schema reject that selector

### Requirement: Explicit language server commands

Kuru SHALL default language servers to off. The configuration and published schema SHALL support an opt-in map of language identifiers to executable commands, arguments and file extensions. Kuru SHALL reject ambiguous extension ownership.

#### Scenario: Explicit language association

- **WHEN** a person configures a command for a language and its extensions
- **THEN** unrelated extensions do not start it and an overlapping association fails validation

### Requirement: Recognize the native image selector

The versioned schema and native parser SHALL accept `image_read` as a native file selector with optional checked path rules, distinct from `file_read`.

#### Scenario: A project diagram rule

- **WHEN** a project allows `image_read` for a matching project path
- **THEN** both schema and parser accept the rule, and ordinary workspace trust still applies to automatic configuration

#### Scenario: A near match

- **WHEN** a native selector uses an unknown spelling for this tool
- **THEN** both reject the rule

### Requirement: Bounded environment references in configuration

Kuru SHALL expand eligible final string values once at activation, after source selection. It MUST preserve written references for inspection, validate expanded values, and keep credential names reserved across layers. It MUST refuse substitutions in policy and variable-name fields.

#### Scenario: An invocation replaces an earlier reference
- **WHEN** a later layer or typed override supplies a model, effort, path, endpoint, argument, executable, OAuth client setting or MCP environment value
- **THEN** only effective values require a lookup and all enforce the usual semantic checks and managed constraints

#### Scenario: Unset, empty, escaped and invalid references
- **WHEN** a user writes `${NAME}`, `${NAME:-fallback}` or `$${`
- **THEN** a present value including empty text wins, only absence selects a default, and the escape emits a literal opening
- **AND** malformed syntax reports the escape and a missing value identifies the variable and source before dependent effects

#### Scenario: One missing server setting
- **WHEN** an active MCP or external agent alias references an unset variable
- **THEN** other aliases remain usable, the unavailable alias reports the error locally and disabled aliases require no lookup

#### Scenario: A credential variable is referenced from another field
- **WHEN** any layer names a credential variable and another field references it
- **THEN** Kuru refuses the reference before loading that value or starting the configured process

#### Scenario: A diagnostic or inspection shows an expanded setting
- **WHEN** a user inspects written configuration or receives a failure involving a reference
- **THEN** the reference remains inspectable and diagnostics, logs and saved records omit the resolved content
- **AND** only documented nonsecret model and effort choices appear as effective user-facing settings

### Requirement: Explicit project effort reset

The parser and published schema SHALL accept boolean false for the top-level effort setting. A missing key inherits the lower layer. False MUST select provider-default effort. A nonempty string MUST keep its provider spelling, including the literal name `default`.

#### Scenario: Three distinct effort choices

- **WHEN** a project sets a named effort and the local file omits effort, sets it to false or assigns the text `default`
- **THEN** the resulting selections are respectively the project effort, no effort argument, and a provider effort named `default`.

#### Scenario: Invalid reset

- **WHEN** the top-level effort is boolean true
- **THEN** validation rejects the value before any provider request.

### Requirement: User choice for new project memory
The parser and published schema SHALL describe `memory.seal_new` as a boolean defaulting to false. Only the user configuration file MAY set it. When enabled, newly initialized project memory including legacy imports MUST start sealed or be refused. Ordinary opens SHALL preserve existing stores. Restoring a native backup SHALL retain its source protection and key identity.

#### Scenario: Repository override
- **WHEN** an automatic, local, explicit, managed or invocation layer attempts to set the choice to either value
- **THEN** parsing refuses the setting even if another layer would supersede it

#### Scenario: Existing plain project
- **WHEN** a user turns the creation setting on after a project already exists
- **THEN** opening that project leaves it unsealed without a native keychain request

### Requirement: Package expectation schema

The published configuration schema and parser SHALL accept a bounded map of package names to exact lowercase SHA-256 digests.

#### Scenario: Invalid declaration

- **WHEN** a package declaration contains a location, invalid name or noncanonical digest
- **THEN** the declaration fails validation without fetching any content

### Requirement: Personal plain terminal preference

The parser and published schema SHALL accept a boolean `ui.plain`. Only the personal user configuration may select it. At interactive startup `--plain` takes priority over `KURU_PLAIN`, then the personal setting. The selected presentation SHALL remain fixed until exit. Without an opt-in the existing full-screen behavior MUST continue.

#### Scenario: Source precedence

- **WHEN** `--plain`, `KURU_PLAIN=1` or the user's `ui.plain = true` selects plain mode
- **THEN** the first line names the winning source and announces plain mode
- **AND** `KURU_PLAIN=0` overrides a personal opt-in unless the flag is present

#### Scenario: Unrelated layers and later edits

- **WHEN** a project, explicit file, managed setting, config edit or session switch supplies another value
- **THEN** it cannot change presentation selected through the personal source or invocation
- **AND** an invalid preference or environment spelling receives an actionable diagnostic

#### Scenario: Redirected streams

- **WHEN** input or output is redirected for an interactive invocation
- **THEN** Kuru refuses with guidance naming `kuru run`
- **AND** noninteractive invocations retain their output contracts

### Requirement: Layer named provider connections

Kuru SHALL accept up to 64 named provider sections, applying the existing configuration order and retaining the source of each effective field. A named Responses connection MUST supply its protocol, endpoint and one credential setting after layering. The parser and published schema SHALL enforce the same supported section shapes. Top-level provider, model and effort remain the project defaults.

#### Scenario: Combine two layers

- **WHEN** a user supplies one connection field and another layer supplies the rest
- **THEN** the selected route uses its own completed section and keeps each field's source
- **AND** typed overrides and dedicated flags follow their ordinary precedence.

#### Scenario: Preserve the existing Responses settings

- **WHEN** a layer uses top-level `api_base` or `api_key_env`
- **THEN** these are the same settings as their counterparts under `providers.responses`
- **AND** duplicate spellings in a single layer fail naming both places, while managed locks apply across both spellings.

#### Scenario: Check every section

- **WHEN** even an unselected section has an unknown key, invalid literal, forbidden field or malformed reference
- **THEN** loading fails with the affected setting identified and no credential value exposed
- **AND** Kuru rejects sections for `codex` and `demo`, any attempt to change the Responses protocol, and an undefined selection.

#### Scenario: Review the effective values

- **WHEN** a person inspects effective configuration from the CLI or terminal
- **THEN** the values and source information remain available under the existing inspection contracts
- **AND** credentials and secret query values are redacted in every URL, including those of inactive connections.

#### Scenario: Save a choice beside several connections

- **WHEN** a person saves a mode, model or effort while connections are inactive or their references are unset
- **THEN** the choice is checked against every managed lock without reading a reference
- **AND** the edit leaves the connection settings unchanged.

#### Scenario: Configure an API key pool

- **WHEN** a provider section selects `api_key_pool`
- **THEN** it MUST supply two or three distinct environment variable names in order, with no simultaneous explicit `api_key_env`, including the legacy Responses spelling
- **AND** an empty, duplicated, interpolated, malformed or oversized pool or a subscription pool fails before activation, even in an unselected section

#### Scenario: Layer a key choice

- **WHEN** two sources supply a pool for the same provider
- **THEN** the higher-precedence list replaces the earlier list as a unit and existing managed locks continue to apply
- **AND** a section with neither choice retains the same required or optional key behavior as before

### Requirement: Per-model assumptions under named providers

The parser and schema SHALL support a bounded `models` map keyed by exact model IDs within provider sections. They SHALL check optional positive limits, effort names, boolean tool support and decimal USD-per-million price strings. A declaration supplies assumptions only for that provider and SHALL NOT select a model or grant a tool.

#### Scenario: Partial overrides and punctuation in IDs
- **WHEN** a file declares limits and prices for a model with a period in its name and a later layer overrides its output rate
- **THEN** the input rate and compatible limits remain in effect for that exact name, and another provider with the same model ID receives none of these values

#### Scenario: Unselected section has malformed facts
- **WHEN** a provider contains an invalid effort, unknown field, invalid rate or a maximum output above its context window
- **THEN** loading fails even if the section is inactive
- **AND** a merged price declaration missing the input or output rate fails before provider activation

### Requirement: Select a Chat Completions connection

A named provider SHALL accept the `chat-completions` protocol with its own required HTTP(S) endpoint and optional API-key environment name. Native validation and the schema SHALL agree on field shapes. The built-in Responses connection MUST retain its fixed protocol. A connection without a key setting MUST send no authorization header.

#### Scenario: Local service beside an authenticated service
- **WHEN** a configuration contains a local connection, a keyed connection and legacy Responses credentials
- **THEN** selecting the local connection sends no key and does not resolve either other credential
- **AND** the keyed connection uses only its configured variable and refuses missing or unusable key material before dispatch

#### Scenario: Validate after layering
- **WHEN** personal and workspace layers supply different fields of one Chat Completions connection
- **THEN** the selected connection respects all ordinary typed overrides, managed constraints and validation of dormant literals
- **AND** no connection can change the built-in Responses protocol or silently use an endpoint borrowed from another section

### Requirement: Configure one provider and model per participant

Kuru SHALL accept bounded `part_models` entries by mode and selector. Each selection names a configured provider, model and optional effort. A mode MAY still supply only its existing Codex model and effort. A person's settings, including older remembered Codex choices, SHALL retain their ordinary layers and remain subject to applicable managed constraints.

#### Scenario: Separate two conflicting choices
- **WHEN** a user file, a saved Codex choice and a later explicit file match the same active actor on a Codex session
- **THEN** the explicit file wins and its removal exposes the saved pair, with the ordinary file taking effect after clear
- **AND** within one layer the exact stable ID takes priority over a unique active name and a complete provider selection takes priority for an identical selector

#### Scenario: Resolve after a membership change
- **WHEN** a mode changes or a dream adds, retires or restores a part
- **THEN** stable selectors stay with the original ID, names follow the unambiguous active holder and inactive selectors are reported without routing calls
- **AND** a relationship uses its own ID and otherwise follows the same inherited choices as an unassigned part

#### Scenario: Reject a malformed selection
- **WHEN** a choice has an unknown provider, a missing model, an unsupported shape or an applicable managed conflict
- **THEN** Kuru rejects it before dispatch and preserves existing remembered choices

### Requirement: Declare an ordered fallback chain

The effective configuration MAY declare `provider_chain` with two or three provider and model selections, each with optional effort. Each entry MUST name an available provider. The first entry MUST match the actor's effective provider, model and any required initial effort to authorize fallback. Neither a mode nor model output can add an alternative.

#### Scenario: Reject unknown or mixed routes
- **WHEN** a selection names an unknown route or a chain combines Codex and an OpenAI API destination
- **THEN** validation refuses the chain identifying the offending entry without printing credentials
- **AND** protocol and resolved destination identify the service even when the alias is unfamiliar

#### Scenario: Match the first entry
- **WHEN** the chosen provider, model or an explicitly required effort differs from the first entry
- **THEN** the actor keeps its existing selection without activating fallback
- **AND** omitting the chain preserves existing behavior
