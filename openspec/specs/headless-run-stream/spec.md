# headless-run-stream Specification

## Purpose
Provide bounded one-shot Run input and versioned public streaming output while preserving exact retry, private-content boundaries and owned settlement when input, output or cancellation interrupts delivery.

## Requirements

### Requirement: Effect-free bounded one-shot input

Explicit `kuru run` SHALL read only redirected stdin, once. Bare Kuru
SHALL require a terminal. Reject selector conflicts, invalid UTF-8, all-blank
input, combined prompts above 131072 bytes and invalid IDs before
workspace, configuration, provider, tool or memory access. IDs must be
nonblank, control-free UTF-8 of at most 128 bytes. Preserve argv bytes for
an empty pipe, label appended data and exit 130 on cancellation awaiting EOF.

#### Scenario: Argument and pipe precedence
- **WHEN** explicit Run receives argv, pipe-only input, argv plus nonempty pipe, an empty pipe or terminal stdin
- **THEN** exactly one bounded prompt follows documented precedence, terminal input is not read and the exact composed request is the existing retry identity input.

#### Scenario: Rejected or interrupted input
- **WHEN** input is malformed, empty, over-bound or interrupted before EOF
- **THEN** no configured authority activates and rejection uses exit 2 or interruption uses exit 130.

#### Scenario: Invalid input across boundaries

- **WHEN** `--resume` and `--continue` straddle `run` or both sources contain only whitespace
- **THEN** neither the parser's subcommand boundary nor the fixed literal label admits a turn. Exit 2 precedes private state and provider contact.

#### Scenario: Turn ID at the public storage limit

- **WHEN** a user supplies a nonblank, control-free ID with exactly 128 UTF-8 bytes
- **THEN** the ID is accepted unchanged. Longer, blank or control-bearing IDs fail before authority. Older completed journals remain available for exact runtime reads and are never truncated or redispatched.

### Requirement: Versioned allowlisted public stream

Run SHALL offer mutually exclusive `--output-format stream-json` and existing final `--json`.

#### Scenario: Emit public progress records
- **WHEN** a caller requests machine-readable streaming output
- **THEN** Stream JSONL v1 MUST use checked monotonic record sequence and fixed started/status/snapshot/gap/terminal kinds, a safe exact turn correlation and bounded redacted/control-safe public fields.
- **AND** Facing progress MUST be labeled a replaceable snapshot with exact turn/request-round and actual snapshot sequence/truncation; unknown watch loss MUST remain distinct from exact broadcast omissions. It MUST NOT serialize raw Event/detail, summaries, histories, tool arguments/results, cognitive/peer bodies, credentials or private actor output.
- **AND** Replay MUST NOT invent missing live identity/order. Existing final JSON MUST preserve TurnOutput shape; debug, compaction, hook and error output MUST remain on stderr.

#### Scenario: Partial progress, lag and round changes
- **WHEN** public activity or facing text advances faster than a consumer, or changes request round
- **THEN** bounded snapshots and explicit gap semantics retain correct turn/round without claiming exact token-loss counts or exposing excluded private payloads.

#### Scenario: Completed and reused result
- **WHEN** one turn completes or an exact completed request is retried
- **THEN** a writable stream receives one terminal record with honest bounded answer/truncation and reused metadata, final JSON remains compatible, and retry causes no provider/tool replay.

### Requirement: Output-independent owned settlement

Stdout MUST NOT block polling or cancellation. Only a bounded writer
without authority may remain blocked. Before exit, Run MUST settle the
same operation and clean up the harness, memory, diagnostics and leases.
A signal MUST NOT rewrite a completed journal. Success requires output
acknowledgment. Attempt one terminal record only if writable. Docs MUST
explain partial or absent output and the limits of replay. A handed-off
dream SHALL retain an independent driver and no command pipes.

#### Scenario: Native exit statuses

- **WHEN** a caller invokes Run on a supported platform
- **THEN** acknowledged success exits 0, including nonfatal tool denial. Input rejection or exact input mismatch exits 2. Overall typed permission or trust refusal exits 3. SIGINT, Ctrl+C or targeted Windows Ctrl+Break exits 130. Broken stdout exits 141. Other failures, including uncertainty or failed cleanup, exit 1.

#### Scenario: Held reader and SIGINT
- **WHEN** an admitted effect or completed answer is followed by a stdout reader that stops draining and SIGINT
- **THEN** cancellation and owned cleanup proceed independently, exit 130 preserves any accepted completion and exact retry returns that completion without replay.

#### Scenario: Interrupted default exit dream
- **WHEN** SIGINT reaches a completed Run during foreground cleanup or exit dream handoff
- **THEN** cancellation prevents new work or cancels a still-owned handoff and awaits cleanup before exit 130. The completed journal remains unchanged. Once the foreground returns, the announced cancel command targets the independent dream.

#### Scenario: Broken output after effect
- **WHEN** stdout closes after admitted work
- **THEN** the same operation settles, owned cleanup completes before exit 141 and no ambiguous tool or provider work is replayed.

#### Scenario: Typed refusal and provider failure
- **WHEN** input mismatch, overall permission denial, provider failure or cleanup uncertainty occurs
- **THEN** public status and exits follow exact typed evidence. No-effect rejection uses 2, overall typed denial 3 and other unresolved or cleanup failure 1. A nonfatal denied tool can complete with exit 0. Raw errors stay out of JSONL and no substring classifier fabricates a no-effect result.

#### Scenario: Resumed explicit turn with default exit dreaming

- **WHEN** an authorized invocation names a turn already in the claimed session
- **THEN** an exact completed result, input mismatch or possibly dispatched unfinished turn requires no provider listing, inference, tool work or exit dream. A new ID still takes the normal model setup and admission path.

#### Scenario: Native pipes and exact retry

- **WHEN** a script selects plain, final JSON or stream JSON with an argument, a pipe or both, then retries through the same session
- **THEN** the input and output contract holds independently of transport. Reuse and refusal after possible dispatch make no new provider requests or tool effects and neither output stream exposes private sentinels.

#### Scenario: Terminal delivery
- **WHEN** Run reaches its terminal result
- **THEN** exactly one terminal record is attempted only when writable. Documentation describes absent or partial terminal delivery on held or broken output without promising replay. The exit dream notice stays off stdout.

### Requirement: Public batch outcomes

Run SHALL report settled tool outcomes individually, including cancellation, unstarted work and uncertain effects. Successful final JSON SHALL preserve the existing TurnOutput and event shape. On failed or interrupted batches, `--json` SHALL make public outcome metadata available without emitting a fabricated answer or disclosing private receipts. Signal handling MUST retain owned cleanup and bounded delivery under blocked output.

#### Scenario: JSON reports a partial batch

- **WHEN** the user stops a JSON run after one call succeeds and another is interrupted
- **THEN** when output is writable the run reports the distinct public outcomes, without private receipt bodies or a successful answer, and preserves the interruption exit code

### Requirement: Actor lifecycle notices

The runtime SHALL project a typed event for each detected crash, stall, recreation and exhausted count. The terminal and headless Run SHALL show the identity, action, reason and replacement count. Stream JSONL MUST use allowlisted status metadata and the existing gap policy. Diagnostics MUST exclude private work, arbitrary failure bodies and panic payloads.

#### Scenario: Failed and recovered worker
- **WHEN** a worker is lost during a turn that succeeds through another peer or ends in error
- **THEN** the terminal and Run report the loss and recovery decision without changing the public answer, and a completed turn retains its events on exact replay.

#### Scenario: Exhaustion
- **WHEN** the last allowed replacement fails
- **THEN** the exhaustion notice names the identity and loss reason and no further replacement is announced.

### Requirement: Headless subscription destination refusal

Headless runs SHALL require usable credentials and a recognized project destination without prompting. An unconfirmed account change MUST fail with a structured refusal naming the change and how to approve it in the terminal. Headless execution MUST NOT grant an approval, disclose account details or send project content to the unconfirmed account.

#### Scenario: First and repeated use
- **WHEN** the first invocation establishes the initial destination in a verified empty project
- **THEN** a later invocation with that same account can proceed without interactive approval.

#### Scenario: Changed destination
- **WHEN** a later run under another account requests an existing or fresh session
- **THEN** the caller receives a refusal with terminal instructions before new provider or tool work. Exact local retries never trigger new inference.

### Requirement: Bounded public speaker selection

A JSONL v1 selecting status and a successful terminal record SHALL carry bounded public identifiers for the speaker, dynamic, rule and any fallback when recorded. The terminal record MUST reflect the last dispatched choice independently of earlier status delivery. Private reasons, scores, notes, messages, contributions and tool data MUST remain absent from this projection. Missing legacy evidence MUST NOT be invented.

#### Scenario: Status coalescing

- **WHEN** a selection status is replaced before a completed record is delivered
- **THEN** the terminal record still identifies the final dispatched choice using public fields only.

#### Scenario: An older recorded choice

- **WHEN** a completed turn predates dynamic identifiers
- **THEN** the existing event replays and no new dynamic or rule is ascribed to it.

### Requirement: Public speaking labels
When a mode declares a way of speaking the terminal and headless answer SHALL identify the effective public voice and its relationship to those represented. Labels SHALL contain no private deliberation. Ordinary output without a declared presentation SHALL remain unchanged.

#### Scenario: Speaking on behalf of another peer
- **WHEN** the configured speaking rule names a represented peer
- **THEN** the public presentation identifies the actual speaker and the represented peer separately.

### Requirement: Retain MCP identity on projected statuses

A public run stream reporting an identified MCP call SHALL include its alias and original name with its unique provider-facing name. Unidentified calls SHALL omit this additional field.

#### Scenario: Known and ordinary tools

- **WHEN** a headless turn contains both identified and ordinary calls
- **THEN** only the identified status includes its corresponding MCP object.

### Requirement: Attach images to explicit one-shot input

An explicit run SHALL accept repeated `--image PATH` options after the normal bounded text intake, with the same checked local capture as the terminal. The one-shot route SHALL never grant itself access. It SHALL bind ordered contents to exact retry, report reductions outside answer bytes and refuse invalid input or unmet permissions without issuing an inference request.

#### Scenario: Repeated flags and exact retry

- **WHEN** a caller submits a question with two files and repeats that input under the same session and turn ID
- **THEN** the first request carries both actual images in order, the exact retry reuses its output and changed input is refused

#### Scenario: A foreground choice is required

- **WHEN** preparing a selected image requires a person to approve file access
- **THEN** Kuru returns a structured permission-required denial and leaves answer output empty

### Requirement: Optional answer checking

When explicit Run receives `--output-schema PATH`, it SHALL validate a bounded local schema before configured authority activates and SHALL bind retries to the schema content. The full settled answer determines the verdict independently of delivery format. A schema mismatch MUST NOT uncommit a turn or hide a higher-priority failure.

#### Scenario: Invalid schema input
- **WHEN** a schema is unreadable, oversized, invalid or references an external resource
- **THEN** exit 2 precedes memory activation, tool work and provider contact.

#### Scenario: Bounded correction
- **WHEN** a facing answer fails validation
- **THEN** the same speaker may correct it up to twice within the turn budget, with no replay of tools, before one public answer settles. Only requests that can produce that answer receive schema instructions or an eligible native constraint.

#### Scenario: Delivery and exact retries
- **WHEN** a checked turn settles or an exact retry reads it
- **THEN** a match allows exit 0. Invalid JSON, missing text or a mismatch produces a distinct diagnostic and exit 4 if no other failure takes precedence. Text mode emits only matches. Final JSON and terminal stream records include the separate verdict. Truncation and redaction never affect the check.

#### Scenario: Changed schema
- **WHEN** a caller adds, removes or changes the schema for the same ID
- **THEN** the request exits 2 without dispatch. An identical retry returns the stored response with its verdict without repeating provider or tool work.

### Requirement: Unconfirmed API recipient in an unattended run

A headless conversation MUST refuse an unknown recipient of existing project data without prompting or granting authority. It MUST preserve subscription refusal semantics and report an API refusal on standard error with status 3, a fixed error name and the next step. No key, endpoint, account identifier or prompt may appear in the refusal.

#### Scenario: New, repeated and changed selection
- **WHEN** the first direct API invocation starts in a verified empty project and a later invocation chooses the same destination
- **THEN** the later invocation can run unattended.
- **WHEN** a new or resumed session selects an unrecognized API recipient in that project
- **THEN** the recipient gets no request and the caller receives `provider_destination_unconfirmed` on standard error with no standard output.

### Requirement: Refuse an unknown assigned recipient without an approval channel

A headless invocation MUST NOT confirm an assigned service on its own. The CLI SHALL report a structured destination refusal with status 3 before the unapproved recipient receives a request. A previous local decision for the exact project and recipient MAY be reused. A project with no history grants no right to assign additional recipients automatically.

#### Scenario: Unconfirmed assigned actor
- **WHEN** a headless turn first reaches a part assigned to an unrecognized service
- **THEN** the service sees no traffic, the process returns a structured refusal and a later unattended run cannot inherit a grant from the refusal
- **AND** after a local confirmation, the same assigned recipient can be used on resume or in another session

### Requirement: Report unattended provider fallback

Headless runs SHALL expose actor moves through the existing event and diagnostic projections, with actual per-route usage available to cost inspection. They MUST NOT grant destination authority. A missing project decision SHALL use the structured destination refusal.

#### Scenario: An unapproved alternative
- **WHEN** a headless run needs to move to a new provider
- **THEN** it stops with status 3 and a redacted structured refusal before contacting that provider

#### Scenario: Account for an approved move
- **WHEN** a confirmed service answers after the previous entry's eligible rejection
- **THEN** recorded usage identifies the failed service and the answering service
- **AND** visible movement notices contain no credentials, private endpoints or remote error bodies
