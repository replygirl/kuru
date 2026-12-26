# model-catalog Specification

## Purpose
Provide sourced, route-aware offline model metadata that enriches live discovery without asserting account availability or gating inference.

## Requirements

### Requirement: Route-aware sourced metadata

Kuru SHALL provide optional model context-window, maximum-output, price, and
capability facts with per-fact provenance. The embedded catalog SHALL be
bounded, versioned, validated at load time, and keyed by provider route plus
model ID; its records SHALL include a source URL and checked date for each
bundled fact. Prices SHALL use exact decimal USD-per-million-token
representations with distinct sources for verified, advertised and configured rates.

#### Scenario: Official Responses record enriches a live model
- **WHEN** the official Responses route discovers a model whose ID has a valid
  matching snapshot record
- **THEN** missing live metadata is filled from the record with pinned-source
  provenance while the live ID, name, efforts, and default effort are retained

#### Scenario: A custom Responses base uses no official facts
- **WHEN** a Responses configuration selects a custom API base
- **THEN** a matching model ID SHALL NOT inherit official OpenAI snapshot limits,
  capabilities, or prices solely from that ID

#### Scenario: Invalid catalog data is rejected
- **WHEN** a catalog asset has a duplicate route-and-ID record, invalid decimal,
  missing source, nonpositive limit, or maximum output larger than its context
  window
- **THEN** catalog loading SHALL fail with a diagnostic instead of enriching a
  model with untrusted metadata

### Requirement: Live discovery and unknown models remain usable

Kuru SHALL treat live provider discovery as the source of account availability
and SHALL enrich it fact-by-fact in this order: validated route advertisement,
route-matched snapshot, matching configured assumption, then absence. It SHALL preserve all provider-supplied
model IDs and effort strings, including unfamiliar values, and SHALL NOT use a
snapshot as a live availability list or inference gate.

#### Scenario: Advertised facts take precedence
- **WHEN** a live discovery record provides a valid context window that differs
  from a route-matched snapshot
- **THEN** the enriched metadata SHALL expose the advertised value and
  advertisement provenance

#### Scenario: Unknown model is selected
- **WHEN** a provider advertises or an explicit configuration selects an unknown
  model ID with no price or window from any source
- **THEN** selection remains permitted, price remains absent, and no availability
  or inference failure is introduced by catalog lookup

#### Scenario: One advertised schedule has priority
- **WHEN** a validated server schedule conflicts with an exact pinned price and a configured rate
- **THEN** only the advertised schedule applies, without filling a missing cache rate from another source
- **AND** an invalid advertisement cannot supply a citation, override a pinned price or make configured assumptions look verified

#### Scenario: Use an explicit model without a listing
- **WHEN** the user supplies efforts, tool support or limits for a model the provider does not list
- **THEN** the facts remain labelled assumptions and do not add the model to discovery
- **AND** an explicit lack of tool support suppresses tool offers, while a positive declaration cannot authorize an operation

### Requirement: Honest context-window fallback

Kuru SHALL resolve a missing context window to a labelled built-in conservative
assumption, or to an explicit configured assumption when one is present. The
configured assumption SHALL apply only after route advertisement and a
route-matched snapshot fail to provide a window; it SHALL NOT override a known
provider ceiling. Resolved assumptions SHALL be distinguishable from verified
facts by provenance.

#### Scenario: Configured fallback replaces the built-in assumption
- **WHEN** a selectable model has no advertised or snapshot context window and
  configuration supplies `assumed_context_window_tokens`
- **THEN** the resolved window SHALL use that positive configured value and be
  labelled as a configured fallback assumption, unless an exact provider model assumption is present

#### Scenario: Known window ignores configured fallback
- **WHEN** a model has a verified advertised or snapshot context window and
  configuration supplies `assumed_context_window_tokens`
- **THEN** the resolved window SHALL retain the verified value and provenance

#### Scenario: Specific assumption comes before general fallback
- **WHEN** the chosen model has an assumed window in its provider section and no advertised or pinned window
- **THEN** fit checks and compaction use the compatible per-model assumption ahead of the general fallback

### Requirement: Subscription API-equivalent price basis

Kuru MAY associate a Codex subscription model with an API-equivalent price basis
only when the live subscription slug exactly matches a documented mapping in the
pinned catalog. It SHALL label that basis as API-equivalent, SHALL keep
subscription context limits route-specific, and SHALL retain documented rate
tiers and cache-write limitations so a later estimator cannot silently flatten
them into a false flat price.

#### Scenario: Exact documented subscription slug receives a labelled basis
- **WHEN** the Codex route advertises an exact catalogued slug with a verified
  API-equivalent mapping
- **THEN** its price metadata SHALL identify the API basis and SHALL NOT claim a
  subscription invoice, quota, or availability guarantee

#### Scenario: Undocumented subscription slug remains unpriced
- **WHEN** the Codex route advertises a slug with no exact documented mapping
- **THEN** the model SHALL retain its live identity and have no snapshot price
  basis

### Requirement: Sourced tokenizer eligibility

Kuru SHALL select a local tokenizer only for a catalog-supported route and model whose encoding mapping has recorded primary-source provenance and an exact dependency/asset version.

#### Scenario: Select the token counter
- **WHEN** a provider request needs a tokenizer for its context estimate
- **THEN** A documented provider family mapping MAY justify the encoding for a real catalog-supported family member but SHALL NOT establish model availability, price, context limit or an encoding for an arbitrary matching string. Unknown IDs, custom Responses bases and models without supported mapping SHALL remain usable with a visibly labelled fallback estimate.

#### Scenario: Supported GPT-5 family model
- **WHEN** a real catalog-supported GPT-5.6 model is selected on a matching native route and the pinned upstream GPT-5 family mapping is validated
- **THEN** its local sizing may use the pinned `o200k_base` tokenizer, labelled as an estimate.

#### Scenario: Unmapped or custom model
- **WHEN** a GPT-6 Astra model without mapping, an unknown model ID, or a custom Responses base is selected
- **THEN** Kuru retains the selected model and effort, uses the conservative fallback for context sizing and does not infer official tokenizer facts from the name.

### Requirement: Current Sol and Luna metadata

Kuru SHALL include sourced exact-ID records for `gpt-6.1-sol` and `gpt-6-luna` on the official Responses and native subscription routes. Official API limits and prices MUST NOT become unsupported subscription limits or billing claims. Provider advertisements SHALL retain precedence and custom routes SHALL inherit no official facts. Earlier exact-ID records SHALL remain available.

#### Scenario: New API models receive verified metadata

- **WHEN** the official Responses route discovers either new exact model ID
- **THEN** absent limits and prices are enriched from verified sources without changing advertised model identity, efforts, or facts

#### Scenario: Subscription metadata remains route specific

- **WHEN** the native subscription route discovers either new exact slug
- **THEN** API-equivalent prices are labelled and undocumented subscription limits and tokenizer mappings remain absent

### Requirement: Fresh discovery after login and on open

Kuru SHALL enumerate its fixed native ChatGPT subscription catalog after either successful browser or device login, without activating workspace-selected provider or memory authority or using a Responses API key.

#### Scenario: Discover available models
- **WHEN** Kuru opens a provider or finishes signing in
- **THEN** Listing SHALL NOT send inference requests. Failed listing SHALL preserve successful authentication and show safe retry guidance without provider response bodies. Ordinary startup and explicit model listing SHALL continue fetching the selected provider's current catalog, preserving newly advertised IDs and effort strings without requiring a Kuru update.
- **AND** Explicit model IDs SHALL remain exact selections; Kuru SHALL NOT introduce family shorthand aliases as part of this change.

#### Scenario: Successful login reveals available models

- **WHEN** browser or device authentication completes and native listing succeeds
- **THEN** login reports success and presents discovered model IDs without sending a completion

#### Scenario: Listing failure does not undo login

- **WHEN** authentication succeeds but post-login listing fails
- **THEN** Kuru retains authentication, reports successful login, and offers `kuru models` retry guidance without leaking a response body

#### Scenario: Newly advertised model appears on the next open

- **WHEN** the provider catalog changes between independent invocations
- **THEN** the next invocation fetches and exposes the new model and its advertised efforts without application or static catalog updates

### Requirement: Refresh the terminal picker on subscription login

After successful terminal login Kuru SHALL show the available subscription models and refresh the active subscription picker with the provider's exact model and effort choices. Catalog failure MUST preserve sign-in and offer retry guidance. A different active inference route MUST retain its own selection.

#### Scenario: Unknown new choice
- **WHEN** a freshly authenticated catalog advertises an unfamiliar model and effort without curated facts
- **THEN** the person can pick them in the same terminal.

#### Scenario: Unavailable catalog
- **WHEN** the provider cannot return a usable listing
- **THEN** the person can still inspect the successful grant and sees a safe way to retry.

### Requirement: Distinguish Chat Completions model facts

Kuru SHALL use the Chat Completions connection's own model listing when available. Selection by exact ID MUST remain possible without discovery. Enrichment, accounting and local sizing MUST preserve the route boundary. Matching a Responses, subscription or demo model name SHALL NOT confer prices, tokenization, effort, window or strict schema support.

#### Scenario: Operate without discovery
- **WHEN** the selected endpoint lacks a listing and a model is explicitly configured
- **THEN** Kuru can issue its turn using only the available matching facts and labelled context assumptions
- **AND** an unresolved price or usage component remains unknown

#### Scenario: Discover an unfamiliar model
- **WHEN** the server advertises model facts alongside an unfamiliar ID or effort
- **THEN** valid facts apply before matching pinned facts or local declarations and unknown names remain available
- **AND** only an explicit positive strict-tool capability for the exact model enables that wire option

### Requirement: Route-scoped discovery for Messages services

Model selection for a Messages route SHALL require an explicit configured or remembered model. Discovery SHALL retain service identifiers and advertised effort capabilities. Context measurement MUST run offline and account for the encoded request, including continuation state and an output reserve. A same-named model on another service grants no capabilities or prices.

#### Scenario: Discover a new model

- **WHEN** the service lists an unknown model and a supported effort value
- **THEN** the catalog preserves the identifiers on that route and the selected values reach inference unchanged
- **AND** missing limits use Kuru's conservative context policy without contacting another endpoint

#### Scenario: No model has been chosen

- **WHEN** a Messages inference launch has neither an explicit model nor a remembered choice
- **THEN** it stops before any provider request and identifies the model listing command
- **AND** a later invocation with a remembered model uses that choice

#### Scenario: Measure a growing conversation

- **WHEN** Kuru sizes longer whole-message prefixes with the other request fields held fixed
- **THEN** neither measured bytes nor estimated tokens decreases
- **AND** the adapter applies the selected output cap and refuses an oversized request locally
