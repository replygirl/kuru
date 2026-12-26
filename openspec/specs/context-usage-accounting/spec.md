# context-usage-accounting Specification

## Purpose
Account for every provider invocation durably and check the complete serialized request against its context budget before dispatch. Preserve reported usage across failures and dream candidates, disclose missing usage and estimated prices honestly, and explain context omissions without deleting stored conversations or memory.

## Requirements

### Requirement: Durable per-invocation accounting

Kuru MUST durably admit one bounded, stable-identity record before each provider dispatch, including deliberation, speaking, consultation, continuation and dream calls.

#### Scenario: Account for an inference call
- **WHEN** an actor begins a provider invocation
- **THEN** Ordered usage observations and the terminal report MUST update that same record, and settlement MUST record success, failure or cancellation without manufacturing missing usage. Duplicate delivery of identical records or observation sequences SHALL be idempotent; a conflicting duplicate MUST fail. Completed exact retry MUST add no invocation.
- **AND** An admitted invocation with no final report SHALL remain visibly incomplete after restart.

#### Scenario: Failed request reports partial usage
- **WHEN** a provider reports usage and later fails or is cancelled
- **THEN** the observed components remain durable, missing components stay unknown, and the invocation is incomplete rather than counted as a successful turn.

#### Scenario: Reconciled duplicate
- **WHEN** a durable-write reply is lost and the same invocation identity and observation are retried
- **THEN** one record remains with one copy of each observed component; a changed payload under the same identity is rejected.

### Requirement: Candidate-independent operational ledger

Usage SHALL live on a per-project permanent operational Dolt branch outside live `main` and dream candidates. A usage commit MUST NOT advance the live revision, enter candidate content, alter promotion eligibility, or be lost when a candidate is abandoned or rejected. The branch SHALL be opened and validated before provider dispatch and follow the owned memory lifecycle; no general writable branch handle SHALL escape `kuru-memory`.

#### Scenario: Open candidate and usage
- **WHEN** a dream candidate remains open while its provider usage is durably observed
- **THEN** the live revision is unchanged, the candidate can still promote when otherwise valid, and usage appears once whether that candidate promotes or is abandoned.

#### Scenario: Invalid operational branch
- **WHEN** the ledger's owned schema, receipt contract or any ledger-owned row (malformed, non-canonically keyed or of an unrecognized class) cannot be validated or migrated at writable open
- **THEN** no unaccounted new provider work begins, while historical inspection reports its uncertainty rather than substituting live-branch totals.

### Requirement: Honest session totals and frozen estimates

Session totals SHALL fold per-invocation records, summing reported input and output tokens only; cached input and reasoning output are subsets and MUST NOT be added again.

#### Scenario: Summarize usage for one session
- **WHEN** the runtime reports token counts and estimated cost
- **THEN** Each component SHALL distinguish missing from explicit zero, and a terminal component SHALL override earlier progress while retaining earlier evidence for terminal-missing components with an incomplete label. Price schedule, basis and source SHALL be frozen at invocation time; later catalog updates MUST NOT reprice history.
- **AND** Subscription pricing SHALL be labelled API-equivalent estimate, never an invoice, quota or known zero. A resumed session lacking its new-session ledger marker SHALL permanently disclose incomplete pre-ledger history.
- **AND** An incomplete money estimate SHALL name each priced term it did not apply, including a long-context tier and a cache-write rate, and a term the fold cannot decide SHALL stay unapplied rather than be applied in part. Each record SHALL retain its raw per-kind token components and its frozen price basis so a later reading can apply a term this version does not price.
- **AND** A reported history or evidence gap SHALL remain its own disclosure and MUST NOT be reported as an unapplied priced term.

#### Scenario: Incomplete resumed session
- **WHEN** `/cost` inspects a session created before ledger markers existed
- **THEN** known current records are shown, but historical totals remain labelled incomplete even if the earlier turn count was zero, and no priced term is named as unapplied for that reason alone.

#### Scenario: Price and usage gaps
- **WHEN** a report lacks cached tokens, terminal usage or a verified price component
- **THEN** the corresponding component or estimate is unknown/incomplete rather than zero; a later catalog price change does not revise the stored estimate basis.

#### Scenario: Unapplied priced term is named
- **WHEN** a schedule prices cache writes, or a long-context tier cannot be decided because the input count was never reported
- **THEN** the estimate stays incomplete, names that term, applies no part of an undecided tier, and keeps the record's raw components and frozen price for a later reading.

### Requirement: Effective-request context fit

Before each inference dispatch, Kuru SHALL estimate the actual effective request with its output reserve, including pending continuations, receipts and eligible historical native groups. Enforce the model window and independent transport limits. Label estimates, sources and actual omission counts. Preserve required input and durable history. Never count remotely or describe a local estimate as an exact provider count or guaranteed upper bound.

#### Scenario: Oversized native continuation
- **WHEN** encrypted pending continuation and matching tool results exceed a small configured window even though visible messages alone appear to fit
- **THEN** the connector refuses before HTTP, preserves the actor-private continuation, and neither tool results nor opaque bytes are silently dropped.

#### Scenario: Remaining space for saved items
- **WHEN** normal compaction and history selection have prepared an ordinary request
- **THEN** the live continuation stays mandatory and earlier private groups are optional
- **AND** the connector adds only complete groups matching the selected history that also fit the final request with its original reserve

#### Scenario: Optional history is omitted
- **WHEN** old visible history must be reduced to fit a request
- **THEN** complete older rows are omitted only from that request, current receipts remain intact, persisted rows remain unchanged, and the reported omission count equals the rows actually omitted.

#### Scenario: Sourced tokenizer request
- **WHEN** the final selected text request uses a supported route and catalog model with a verified encoding mapping
- **THEN** the preflight uses the pinned tokenizer-derived estimate and structural allowance on that final request, labels its provenance and checks it with the output reserve before dispatch.

#### Scenario: Unsupported or opaque request
- **WHEN** the selected request uses an unmapped model, custom Responses base or opaque pending output items
- **THEN** the preflight labels its whole-body byte fallback or mapped-route mixed native estimate respectively, without deleting transmitted pending bytes, changing model choice or adding a remote counting call.

#### Scenario: Optional native groups

- **WHEN** an admitted historical group would exceed the remaining request allocation
- **THEN** Kuru may omit that whole group while retaining ordinary history and SHALL measure and report the actual selected groups and omissions
- **AND** historical groups yield before any older optional history row and never replace required instructions, tool schemas, current user input, live calls, pending bytes or receipts

#### Scenario: Known and unknown model limits

- **WHEN** the window is unknown
- **THEN** a documented, visibly labelled conservative assumption allows inference
- **AND** when mandatory material plus the output reserve exceeds the selected window Kuru refuses before network dispatch

#### Scenario: Native ranges in a mapped request

- **WHEN** the selected connector retains prior output items across pending hops or eligible historical groups
- **THEN** each native range uses the labelled byte heuristic and all remaining serialized text uses the verified local tokenizer plus a structural allowance without modifying the actual request
- **AND** unmapped or custom routes retain a whole-body byte heuristic plus the same allowance

### Requirement: Compaction invocation fit and accounting

Every automatic or manual compaction provider request SHALL use a distinct typed compaction phase and the ordinary durable invocation ledger before dispatch.

#### Scenario: Prepare the summarization request
- **WHEN** Kuru evaluates a compaction model invocation
- **THEN** Its stable identity MUST bind the real operation together with the exact actor, session, view, revision and source range, so an exact operation retry cannot duplicate dispatch while a later operation can retry an unchanged source after a terminal failure or cancellation.
- **AND** Its input estimate MUST cover the exact instruction, prior cursor-selected summary, selected whole source rows and structural allowance; its output reserve MUST be the configured compaction reserve rather than the later ordinary request reserve.
- **AND** Reported usage, cancellation, failure, incomplete evidence, frozen price and accepted lost-reply recovery SHALL follow the same accounting contract as other provider invocations. The estimate itself MUST be pure and MUST NOT make an extra provider request.

#### Scenario: Summary request reports usage then fails
- **WHEN** a compaction request reports partial usage and then fails or is cancelled
- **THEN** its stable actor/session/source-range invocation retains that partial evidence as incomplete, the summary cursor does not advance, and retry does not rewrite the usage as an ordinary speaking call.

#### Scenario: Compaction input cannot fit
- **WHEN** the instruction, prior summary, one complete next source row and compaction output reserve exceed the effective model window
- **THEN** Kuru refuses before provider dispatch, records no invented usage and leaves the existing summary and cursor unchanged.

### Requirement: Per-actor model facts and provider timing

Before dispatch the runtime SHALL resolve one model and effort for the acting identity. Context window, output bounds, compaction fit, request, cache identity and frozen price MUST use that resolution for the applicable phase. The durable invocation SHALL retain effort and provider attempt durations when known. Timing excludes permit waits and context preparation. Compaction stays a separate invocation. Missing historical time remains unknown.

#### Scenario: Two actors in a turn
- **WHEN** two participants use models with different windows, reserves and prices
- **THEN** their requests, fit decisions and usage records use their own model facts, including consultation, dream and compaction work.

#### Scenario: Wait, compaction and retry
- **WHEN** a request waits for a permit, compacts and then retries provider inference
- **THEN** provider time excludes the wait. The compact invocation has its own time and the ordinary attempts are distinguishable.

### Requirement: Actor totals share the session ledger

An on-demand actor breakdown SHALL fold the same immutable invocation evidence as session usage, retaining every stable actor including archived parts and relationships. Summed counts and token components MUST match the session fold. Failed, cancelled and incomplete work keeps the same evidence, uncertainty and unapplied-price labels. Provider time is a sum of attempts, independent of wall time.

#### Scenario: Incomplete and historical records
- **WHEN** a session contains partial, pre-timing, dream, consultation and compaction records and an archived identity
- **THEN** each invocation contributes once to the corresponding actor, with unknown time and price reported honestly.

### Requirement: Phase-specific deliberation facts

A tiered deliberation request MUST fit and account against the resolved tier's window, reserve, effort, cache identity and price. Speaking, consultation, dreaming and compaction SHALL retain their ordinary choices. Session and part costs MUST reconcile with the same invocation ledger.

#### Scenario: A tiered turn compacts
- **WHEN** an actor needs a summary while preparing a deliberation request under a different model
- **THEN** its summary uses the ordinary compact model, price and window and charges one separate invocation. Deliberation still uses its selected tier.

#### Scenario: Accounting for the final answer
- **WHEN** an actor deliberates and speaks using different selections
- **THEN** each call carries the actual model, effort and frozen price and the sums agree with session and actor totals.

### Requirement: Measure visual input separately from text

Kuru SHALL measure each selected image with a documented local estimate based on dimensions. Only actual visual input data is excluded from text tokenization and the independent text transport limit. It SHALL preserve exact final body bytes, text structure, native output ranges and existing context reserves, without a remote counting call.

#### Scenario: A mixed request

- **WHEN** a mandatory image and text fit the context window but the encoded image would exceed a text-only estimate
- **THEN** Kuru retains the image, accounts for its visual tokens including in a continued request, and does not refuse or request compaction based on encoded pixel length

#### Scenario: Independent refusals

- **WHEN** the effective request fits the image count and payload limits but its reserved output and estimated input exceed the window
- **THEN** Kuru refuses before inference under the context-window diagnostic and retains the actor's pending state

### Requirement: Bound visual input through admission and history

Kuru SHALL check cumulative prepared image bytes, count and normalized dimensions before the first user message append. Required visual input SHALL survive request fitting intact or fail before dispatch. Previously retained images SHALL contribute to actual visual input sizing when selected, with whole-message history omissions accounted for and original records preserved.

#### Scenario: An oversized group

- **WHEN** individually valid images exceed an aggregate message bound
- **THEN** the local submission fails before any partial append or provider dispatch

#### Scenario: History exceeds an image limit

- **WHEN** required input fits but the candidate history exceeds a visual limit
- **THEN** Kuru can use a fitting prefix for compaction or omit optional history with omission accounting, without mutating the source records

### Requirement: Account for a hosted search

Each submitted hosted search SHALL have its own durable invocation admitted before dispatch on the originating session's usage ledger. Kuru MUST bind it to the actor, operation, effective model and actual subscription route, record provider timing and reported usage, and settle success, failure or cancellation through the usual accounting rules. A search MUST count as a normal tool call.

#### Scenario: Verified search and replay

- **WHEN** the provider answers a search and the completed turn is retried
- **THEN** the ledger reflects one additional search invocation and replay sends no further request

#### Scenario: Search fails or is cancelled

- **WHEN** a search fails or is interrupted after admission
- **THEN** observed usage and attempt intervals remain attributable to the same invocation and missing components remain unknown
- **AND** denied calls and failed accounting admission dispatch no search

### Requirement: Worker requests and actual provider attempts

The ledger SHALL admit and settle each worker inference under the originating turn, session and part, using the selected model and price terms. Every provider attempt, including a retry, MUST pass a per-worker request bound before dispatch. Cancellation MUST settle an admitted request with observed usage intact.

#### Scenario: Retry inside a worker

- **WHEN** a provider retries a worker call after a transient error or credential rotation
- **THEN** every send spends an attempt and the cap prevents another send
- **AND** the worker reports reaching the cap and its ledger entry retains the attempts already made

#### Scenario: Cancel with usage

- **WHEN** the turn is cancelled after a worker reports usage and before its answer arrives
- **THEN** the worker dispatch settles as cancelled and its usage appears once in the originating session and part totals

### Requirement: Distinguish advertised and assumed prices

Each invocation SHALL retain its actual provider name, model and any applied price schedule with its basis. Session and actor totals SHALL keep provider-advertised and configured estimates separate from API-standard and API-equivalent estimates. A missing rate SHALL remain unknown. Historical records SHALL retain the prices and source labels captured at dispatch.

#### Scenario: Rates change between turns
- **WHEN** a session resumes with changed or removed provider assumptions
- **THEN** estimates for earlier invocations still use the stored schedule and show its original source
- **AND** older records containing only verified API rates remain readable

#### Scenario: Mixed session uses several sources
- **WHEN** the terminal shows costs for a session containing assumed, advertised and unpriced requests
- **THEN** the source labels remain distinct in the session and part views and the missing price is disclosed
- **AND** the standing cost indicator cannot present one source as the whole cost

### Requirement: Account for Messages cache usage

Kuru SHALL combine reported new input, cache reads and cache writes exactly once for the total input of a Messages request. It MUST retain reads and writes as distinct optional components. Missing observations MUST remain distinguishable from measured zeroes in the ledger and user display.

#### Scenario: Receive cumulative counts

- **WHEN** a Messages stream starts with ordinary input, cache reads and cache writes and later updates its cumulative output
- **THEN** input includes all three components exactly once and output uses the final observation
- **AND** the session can distinguish the cached portion from the cost of creating the cache

#### Scenario: Unknown price or incomplete observation

- **WHEN** the selected service reports a cache component without a known price or a historical record lacks the field
- **THEN** the cost view identifies unpriced work and unknown observations
- **AND** existing sessions remain readable without silently attributing usage to another service

### Requirement: Report the provider and outcome of each inference attempt

The usage ledger SHALL retain each measured inference attempt's fixed outcome and elapsed time under its invocation's configured provider. The detailed cost projection SHALL identify the service and distinguish rejections from answered calls. Kuru MUST exclude credentials, their variable names and remote diagnostic content from attempt records and presentation.

#### Scenario: Several requests produce one answer

- **WHEN** a provider rejects three dispatches before another configured key returns a completion
- **THEN** the ledger has four ordered attempts under one invocation and the cost view reports the rejections and the provider that answered
- **AND** usage and pricing accrue only from actual observations

#### Scenario: A transport is interrupted

- **WHEN** the provider call ends without a terminal transport outcome
- **THEN** the recorded attempt remains unconfirmed and cannot authorize a replay
- **AND** an old duration without outcome evidence remains readable without implying success
