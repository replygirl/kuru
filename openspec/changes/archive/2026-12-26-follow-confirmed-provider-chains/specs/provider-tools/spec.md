## MODIFIED Requirements

### Requirement: Bounded provider retry and credential rotation

Responses API-key and native ChatGPT subscription catalog and completion
operations SHALL share a private send and attempt budget across provider
retries, recovery from explicitly refused historical reasoning, rejected-401 credential rotation, bounded diagnostics, and backoff.

#### Scenario: Recover from a provider error
- **WHEN** the connector evaluates a failed attempt for retry or a change of credentials
- **THEN** the connector MUST detect missing headers on each attempt and
  silence between catalog reads. It MUST allow progressing reads to finish
  across any number of silence windows within the existing byte limit.
  Successful completion headers begin the existing stream silence checks.
- **AND** A single credential operation MUST execute at most four application HTTP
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
  API-key environment resolution MUST occur once for each attempted key in an operation.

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

#### Scenario: Reach an approved reserve key

- **WHEN** an API provider has an explicit pool and the current key exhausts its permitted retries on a qualifying rate limit or HTTP 500 or 503 rejection before acceptance
- **THEN** the connector MAY select the next declared variable for that same endpoint and protocol, observing applicable retry guidance and cancellation
- **AND** each selected key retains the single-key limits and one total ceiling of nine provider sends covers all pool members for the request, including retries and historical recovery
- **AND** the replacement remains selected for that actor and turn, while a fresh turn starts at the first key

#### Scenario: Preserve terminal outcomes and the issuing key

- **WHEN** a credential is missing, the selected route makes the rejection terminal, the transport outcome is ambiguous, the stream has begun, the operation was cancelled or a server minimum cannot be represented
- **THEN** a reserve key MUST NOT receive the request
- **AND** a 401, quota or billing rejection on a Responses API connection cannot select another key, and a subscription connection has no API key reserve
- **AND** a live tool continuation stays on the issuing credential even if it rejects the continuation before acceptance, and optional native input MUST be selected again for any different credential

#### Scenario: Exhaust a declared chain
- **WHEN** one actor request encounters explicit qualifying pre-acceptance rejections until a provider has exhausted its retries and any configured reserves
- **THEN** Kuru MAY advance only to the next declared and admitted provider and model, respecting provider delay minimums and cancellation
- **AND** at most nine inference sends cover the entire request, including retries, authorization replay, reserve keys and chain alternatives
- **AND** exhausting the budget or alternatives ends with a bounded Kuru diagnostic and each observed provider attempt has its own outcome under the actual service

#### Scenario: Respect the issuer's terminal decisions
- **WHEN** a subscription receives a 429 with a quota code it treats as a rate limit
- **THEN** it may exhaust its retries and advance to a confirmed compatible entry
- **AND** the same quota rejection on a Responses API-key route, terminal billing errors, unrecovered 401, missing credentials, ambiguous transport, accepted or partial streams, live tool receipts and cancellation never authorize an alternative

### Requirement: Use the assigned provider through the actor's call

Kuru SHALL use the selected actor's effective provider, model and effort for deliberation, consultation, speech, dreaming and compaction. The corresponding model facts, capabilities, budget and ledger entry MUST agree with the request. Only a checked recipient MAY receive the context. The additional selection MUST preserve the existing tool, prompt and memory boundaries.

#### Scenario: Parallel actors and a tool receipt
- **WHEN** two participants use separately confirmed services and one invokes a tool
- **THEN** each service receives only the appropriate actor history and the tool receipt returns to its issuer
- **AND** the issuer's provider-bound tools and delegated worker keep that assignment and the ledger reports the actual route

#### Scenario: Distinct memory recipients
- **WHEN** an assignment points to another service
- **THEN** an approval for disclosing parent or personal records to the default service confers no authority to send them to that other service
- **AND** another provider's encrypted or native reasoning state is unavailable

#### Scenario: Refuse an unavailable route
- **WHEN** an assigned provider cannot be admitted or rejects the selected model
- **THEN** Kuru reports the affected participant and selection without dispatching it on the project's default service

#### Scenario: Retain a replacement for the active operation
- **WHEN** a qualifying rejection moves an actor to a configured alternative
- **THEN** later phases in the operation retain that provider, model and effort for this actor, with a new turn starting from its ordinary choice
- **AND** the replacement receives only its admitted memory and tools under its own model capabilities, prices and budget
- **AND** its request carries the actor's current input once without duplicating history or inheriting another provider's private continuation

### Requirement: Route a named Responses invocation

Kuru SHALL take the wire protocol, credential variable, endpoint, model facts and accounting route from the same effective selection. Named routes MUST NOT inherit the existing Responses endpoint, API key variable, another provider's saved model or effort, or subscription credentials. The subscription destination stays fixed. A failed request MUST NOT switch providers implicitly.

#### Scenario: Pick one configured route

- **WHEN** a file, typed assignment or provider flag chooses one of two connections
- **THEN** only the selected endpoint receives its configured key
- **AND** the matching saved choice and route-specific accounting apply without using facts from another service.

#### Scenario: Use a built-in route beside named sections

- **WHEN** a file selects the subscription with separate API connection settings
- **THEN** `--provider responses` uses the effective Responses settings
- **AND** selecting the subscription continues to use only native authentication and its fixed destination.

#### Scenario: Choose an explicit alternative
- **WHEN** a configured chain applies to a named Responses route
- **THEN** the original connection stays fixed during all ordinary retries
- **AND** only a qualifying rejection and an explicit approved alternative can move a fresh request to a different provider
