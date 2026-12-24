# Spec Delta

## MODIFIED Requirements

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

### Requirement: Output-independent owned settlement

Stdout MUST NOT block polling or cancellation. Only a bounded writer
without authority may remain blocked. Before exit, Run MUST settle the
same operation and clean up the harness, memory, diagnostics and leases.
A signal MUST NOT rewrite a completed journal. Success requires output
acknowledgment. Attempt one terminal record only if writable. Docs MUST
explain partial or absent output and the limits of replay.

#### Scenario: Native exit statuses

- **WHEN** a caller invokes Run on a supported platform
- **THEN** acknowledged success exits 0, including nonfatal tool denial. Input rejection or exact input mismatch exits 2. Overall typed permission or trust refusal exits 3. SIGINT, Ctrl+C or targeted Windows Ctrl+Break exits 130. Broken stdout exits 141. Other failures, including uncertainty or failed cleanup, exit 1.

#### Scenario: Held reader and SIGINT
- **WHEN** an admitted effect or completed answer is followed by a stdout reader that stops draining and SIGINT
- **THEN** cancellation/settlement and owned cleanup proceed independently, exit 130 preserves any accepted completion and exact retry returns that completion without replay.

#### Scenario: Interrupted default exit dream
- **WHEN** the completed Run starts its configured exit dream and SIGINT arrives during held inference
- **THEN** the original token cancels that same controlled shutdown, all ownership cleanup is awaited before exit 130 and the completed turn journal remains unchanged; already-cancelled tokens do not start a new exit dream.

#### Scenario: Broken output after effect
- **WHEN** stdout closes after admitted work
- **THEN** the same operation settles, owned cleanup completes before exit 141 and no ambiguous tool/provider work is replayed.

#### Scenario: Typed refusal and provider failure
- **WHEN** input mismatch, overall permission denial, provider failure or cleanup uncertainty occurs
- **THEN** public status and exits follow exact typed evidence, raw error bodies stay out of JSONL and no substring classifier fabricates a no-effect result.

#### Scenario: Resumed explicit turn with default exit dreaming

- **WHEN** an authorized invocation names a turn already in the claimed session
- **THEN** an exact completed result, input mismatch or possibly dispatched unfinished turn requires no provider listing, inference, tool work or exit dream. A new ID still takes the normal model setup and admission path.

#### Scenario: Native pipes and exact retry

- **WHEN** a script selects plain, final JSON or stream JSON with an argument, a pipe or both, then retries through the same session
- **THEN** the input and output contract holds independently of transport. Reuse and refusal after possible dispatch make no new provider requests or tool effects and neither output stream exposes private sentinels.
