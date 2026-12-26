## MODIFIED Requirements

### Requirement: Typed native tool continuations

The connector SHALL translate typed tool-use and result blocks without parsing new receipt prose. Live pending calls MUST preserve ID checks, order and string versus JSON encoding. Historical text SHALL remain inert. Opaque reasoning MAY be resupplied only with its verified group from the producing part's own eligible history. Both native OpenAI routes SHALL retain completed text projection and tool order.

#### Scenario: Multiple current receipts

- **WHEN** a completion requests multiple tool calls and matching typed receipts arrive in a different order
- **THEN** the next native request sends each result once in pending call order and retains that actor's exact native continuation.

#### Scenario: Receipt mismatch or actor isolation

- **WHEN** a receipt lacks a pending call, duplicates an ID, or belongs to another actor
- **THEN** it cannot complete a different actor's native continuation or bypass validation.

#### Scenario: Legacy text after a new turn

- **WHEN** a new user turn follows a historical JSON-looking tool record without a live pending continuation
- **THEN** the old record remains historical data and does not reconstruct opaque reasoning or authorize tool execution.

#### Scenario: Legacy receipt for a pending call

- **WHEN** a legacy string receipt arrives at the established live pending-call boundary
- **THEN** a matching call identity is required before adaptation
- **AND** arbitrary JSON-looking text elsewhere cannot become executable tool structure

#### Scenario: A verified historical tool group

- **WHEN** the connector has the native item, its exact typed calls and all settled matching receipts from the same authorised historical group
- **THEN** the provider receives the ordered items with each result once and Kuru dispatches no tool from those records
- **AND** no other part, session, model or account receives them

### Requirement: Preflight the effective provider request

The connector SHALL expose one pre-dispatch hook after selected input, eligible historical items and actor-local pending continuation are assembled. It SHALL provide non-content measurements and the selected fit policy and MAY return a typed `ContextTooLarge` refusal. Check final fit at that construction boundary before HTTP on every attempt. Preserve actor-private pending bytes under lock, ordered results and the independent transport limit.

#### Scenario: Two-call continuation

- **WHEN** two tool results complete one pending native call batch containing opaque reasoning
- **THEN** preflight measures the exact continued request and rejects an oversized mandatory chain before HTTP
- **AND** no preflight measurement emits opaque content to runtime, trace, journal or UI

### Requirement: Bounded provider retry and credential rotation

Responses API-key and native ChatGPT subscription catalog and completion
operations SHALL use one private send and attempt budget across provider
retries, recovery from explicitly refused historical reasoning, rejected-401 credential rotation, bounded diagnostics, and backoff.

#### Scenario: Recover from a provider error
- **WHEN** the connector evaluates a failed attempt for retry or a change of credentials
- **THEN** the connector MUST detect missing headers on each attempt and
  silence between catalog reads. It MUST allow progressing reads to finish
  across any number of silence windows within the existing byte limit.
  Successful completion headers begin the existing stream silence checks.
- **AND** An operation MUST execute at most four application HTTP
  sends in total, at most three provider endpoint sends, at most two retry
  delays, at most one logical credential rotation, and at most two refresh HTTP
  sends; the second refresh send is permitted only after the first is proved not
  dispatched.
- **AND** A provider retry MUST reserve sufficient remaining send capacity
  for any started rotation and provider replay.

#### Scenario: Decide whether to retry
- **WHEN** a provider request encounters a failure
- **THEN** The application MAY repeat an unchanged request only after an explicit provider HTTP rejection
  with status 429, 500, or 503 before a successful JSON body or SSE stream is
  accepted.
- **AND** Responses API quota or billing codes, all other statuses, ambiguous
  transport outcomes, malformed or incomplete bodies, accepted streams, partial
  completion output, and any provider error after response acceptance MUST remain
  terminal and MUST NOT be replayed. A definite pre-output rejection of optional historical reasoning permits only the distinct replacement described below.
- **AND** A received native subscription 401 MAY use
  the one logical rotation and replay only within the same operation budget; a
  second 401 is terminal. The route, account, session, request body, actor-local
  pending state, and tool-execution ordering MUST remain unchanged through retries
  until the ordinary update after one fully validated completion.
- **AND** The request body
  and actor-local protocol input MUST be built once and cloned for each ordinary retry.
  API-key environment resolution MUST occur once per operation.

#### Scenario: Rejected historical reasoning can be left out once

- **WHEN** a request includes optional saved items and the provider explicitly rejects them with `invalid_encrypted_content` in HTTP 400 or 422, or a terminal SSE error before any output or usage
- **THEN** the connector may use the prepared plain input once within the same operation and send budget, preserving mandatory content, live continuation, actual tool results and recipient
- **AND** Kuru reports the recovery, counts both attempts and never repeats a tool, retries the replacement or interprets error prose as authorization

#### Scenario: Determine the next retry time
- **WHEN** a provider response is eligible for retry within the remaining operation budget
- **THEN** The implementation MUST inspect at most one bounded Retry-After value without
  rendering it. It MAY accept delta-seconds or an exact canonical IMF-fixdate and
  otherwise uses a bounded jittered fallback.
- **AND** It MUST NOT shorten a valid server minimum or count the authorized
  wait as provider silence. A delay outside the representable clock range
  MUST terminate without a fallback replay. Cancellation MUST end a scheduled
  wait before another attempt.
- **AND** Exhaustion MUST
  return fixed redacted text and the application attempt count, without remote
  body, header, URL, token, or raw transport-chain values.
- **AND** The fallback bases MUST be 500 milliseconds then one second with equal jitter
  in each `[base / 2, base]` interval. The implementation MUST seed once per
  operation from the existing OS entropy source and use the upper bound if entropy
  is unavailable.
- **AND** It MUST use the greater of a valid header minimum and jittered
  fallback, round a positive date-derived fractional wait up, and supply only
  private fixed clock/seed controls to tests.

#### Scenario: Own a credential rotation
- **WHEN** a refresh operation may replace the stored credential
- **THEN** Refresh remains an owned rotating-credential operation under the existing
  credential lease. The caller MUST grant its RefreshAllowance with an absolute
  `std::time::Instant` capped by the auth dispatch limit when granted.
  A worker starting later MUST NOT re-anchor or
  extend that authorization.
- **AND** The owner MUST check caller closure and this
  deadline before its first and each subsequent OAuth POST.
- **AND** It MAY repeat exactly
  one refresh POST only for auth-local `reqwest::Error::is_connect` when the
  pinned connector graph establishes every applicable `ErrorKind::Connect` site
  occurs during connection acquisition before `pooled.try_send_request`, and a
  native fixture observes zero OAuth POSTs. Proxy CONNECT traffic is not an OAuth
  POST proof.
- **AND** The implementation MUST classify that exact audited auth-local
  `is_connect` result first, including when the same connection-acquisition error
  also reports a timeout or arises while acquiring direct or proxy transport. `is_timeout`, proxy use, or observed CONNECT traffic MUST NOT independently
  establish that the token POST was absent.
- **AND** Every other final canceled/send error,
  timeout, proxy outcome, HTTP response, response loss, or possibly dispatched
  outcome MUST NOT be replayed. It MUST instead reconcile the exact durable
  new-generation, pending, or unknown state.
- **AND** A lower HTTP/1 layer internally
  returning an unaccepted request MUST NOT be inferred from the final reqwest
  canceled/send result because auth does not receive that request-object proof.

#### Scenario: Prepare the refresh before publication
- **WHEN** the refresh owner prepares to mark a credential as pending
- **THEN** The owner MUST prepare and clone the secret-bearing refresh request before it
  publishes pending, then publish and reread the exact pending record under the
  retained lease before any OAuth POST. Local preparation failure makes zero HTTP
  calls and leaves the record unchanged.
- **AND** The shared rotation permission is used
  by expiry resolution, received 401, or reuse of a durably newer generation;
  newer-generation reuse consumes no refresh HTTP send. Once rotation starts,
  the RefreshAllowance MUST reserve one provider replay and the caller MUST NOT
  reclaim that reservation while the owner is live.

#### Scenario: Resolve the pending generation
- **WHEN** a refresh has published pending state
- **THEN** After pending state is published, every return path MUST reconcile an exact
  old-token rollback, exact new-generation record, or exact pending record before
  releasing its lease; unreadable, missing, or mismatched state MUST be reported
  as unknown. Caller loss or caller deadline MAY stop waiting, but MUST NOT cancel
  post-dispatch response and publication reconciliation.
- **AND** If no OAuth POST was
  dispatched and the owner stops before dispatch, it MUST attempt and reconcile
  the exact rollback before lease release; an uncertain rollback publication
  remains pending/unknown. The owner MUST remove the outer whole-refresh timeout
  that can cancel it, using bounded phase deadlines instead.
- **AND** The provider and
  refresh clients MUST explicitly disable library policy retries; this requirement
  MUST NOT alter generic MCP, A2A, browser/device login, logout, or
  authentication-management behavior.

#### Scenario: Rejected provider response uses the shared budget
- **WHEN** one completion receives a rejected 503, a rejected subscription 401,
  a successful checked rotation, and then a successful provider response
- **THEN** it makes exactly four application sends, at most three provider sends,
  exactly one logical rotation, and returns the completed result with the same
  route, account, session, and tool ordering; its pending state changes only by
  the ordinary update after that validated result

#### Scenario: Accepted or ambiguous provider result is never replayed
- **WHEN** a completion request is accepted and then its JSON or SSE body is
  malformed, partial, idle, canceled, or disconnected, or a raw peer reads the
  full request and closes without a response
- **THEN** it returns one fixed terminal failure with no later provider send or
  public partial completion

#### Scenario: Proved-undispatched refresh can repeat once
- **WHEN** the native HTTP/1 refresh fixture observes the audited auth-local
  `is_connect` connection-acquisition result before the OAuth POST reaches its
  endpoint and the shared budget reserves refresh and provider replay capacity
- **THEN** the owned worker may make one further OAuth POST, the fixture observes
  zero POSTs before that second execution, and the successful rotation publishes
  exactly one newer credential generation

#### Scenario: Possibly dispatched refresh reconciles without replay
- **WHEN** an OAuth POST has an HTTP response, response loss, a timeout outside
  the audited auth-local `is_connect` connection-acquisition class, or any other
  transport result outside that exact class
- **THEN** the owner does not replay it and reconciles an exact durable pending
  or newer-generation record, or reports unknown state, before lease release

#### Scenario: Delay exceeds former sleep allowance
- **WHEN** a retryable rejection supplies a representable minimum longer than
  thirty seconds and the shared send budget allows another request
- **THEN** cancellation remains available and a replay cannot precede that minimum

#### Scenario: Delay cannot fit the operation deadline
- **WHEN** the selected delay cannot be represented
- **THEN** the operation returns a fixed exhaustion failure without sleeping or
  sending a replay
