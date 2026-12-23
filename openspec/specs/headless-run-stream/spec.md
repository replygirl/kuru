# headless-run-stream Specification

## Purpose
Provide bounded one-shot Run input and versioned public streaming output while preserving exact retry, private-content boundaries and owned settlement when input, output or cancellation interrupts delivery.

## Requirements

### Requirement: Effect-free bounded one-shot input

Explicit `kuru run` SHALL accept optional argv and redirected UTF-8 stdin once, validate the aggregate 1–131072-byte nonblank prompt before any workspace/configuration/provider/tool/memory authority activates, preserve argv bytes for an empty pipe and compose nonempty argv plus pipe with a documented literal-data label. TTY stdin MUST NOT be read. Bare Kuru MUST retain its interactive terminal requirement. Invalid UTF-8, over-bound or empty input MUST reject before authority; cancellation while waiting for stdin MUST exit 130 only at that effect-free boundary.

#### Scenario: Argument and pipe precedence
- **WHEN** explicit Run receives argv, pipe-only input, argv plus nonempty pipe, an empty pipe or terminal stdin
- **THEN** exactly one bounded prompt follows documented precedence, terminal input is not read and the exact composed request is the existing retry identity input.

#### Scenario: Rejected or interrupted input
- **WHEN** input is malformed, empty, over-bound or interrupted before EOF
- **THEN** no configured authority activates and rejection uses exit 2 or interruption uses exit 130.

### Requirement: Versioned allowlisted public stream

Run SHALL offer mutually exclusive `--output-format stream-json` and existing final `--json`. Stream JSONL v1 MUST use checked monotonic record sequence and fixed started/status/snapshot/gap/terminal kinds, a safe exact turn correlation and bounded redacted/control-safe public fields. Facing progress MUST be labeled a replaceable snapshot with exact turn/request-round and actual snapshot sequence/truncation; unknown watch loss MUST remain distinct from exact broadcast omissions. It MUST NOT serialize raw Event/detail, summaries, histories, tool arguments/results, cognitive/peer bodies, credentials or private actor output. Replay MUST NOT invent missing live identity/order. Existing final JSON MUST preserve TurnOutput shape; debug, compaction, hook and error output MUST remain on stderr.

#### Scenario: Partial progress, lag and round changes
- **WHEN** public activity or facing text advances faster than a consumer, or changes request round
- **THEN** bounded snapshots and explicit gap semantics retain correct turn/round without claiming exact token-loss counts or exposing excluded private payloads.

#### Scenario: Completed and reused result
- **WHEN** one turn completes or an exact completed request is retried
- **THEN** a writable stream receives one terminal record with honest bounded answer/truncation and reused metadata, final JSON remains compatible, and retry causes no provider/tool replay.

### Requirement: Output-independent owned settlement

Stdout writing MUST NOT prevent polling the controlled turn or cancellation. One bounded stdout-only writer MAY remain blocked until process termination but MUST hold no runtime authority. Interruption SHALL await the same admitted work plus foreground harness, memory, diagnostic and lease cleanup. Success SHALL await acknowledged output. A handed-off dream SHALL retain an independent driver and no command pipes.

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
