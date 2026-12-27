# provider-tools Specification

## Purpose
Connect peer actors to supported inference and authentication transports,
workspace tools, MCP servers and A2A peers through extensible interfaces with
explicit authority, bounded execution and protected private state.

## Requirements

### Requirement: Supported OpenAI transport

The application SHALL support native ChatGPT OAuth authentication and direct
OpenAI subscription inference, and Responses API authentication through a
configurable environment variable, with dynamically discovered models and
available effort settings.

#### Scenario: Dispatch directly to OpenAI
- **WHEN** Kuru selects an OpenAI authentication and inference route
- **THEN** Login, refresh, status and logout MUST manage only
  Kuru's checked private credentials. The application MUST NOT require or embed
  the Codex CLI/app-server or switch billing routes after authentication failure.
- **AND** An automatic-ancestor Responses route MUST receive matching workspace approval
  before Kuru reads its named environment variable or contacts its API base;
  fixed ChatGPT login and logout MUST NOT read an unrelated workspace-selected
  API-key environment variable.
- **AND** The connector MUST report incompatibility only
  for complete bounded responses that positively contradict a required contract
  semantic; ordinary authentication, transport, incomplete-stream, optional-field,
  and model-output validation failures MUST retain their existing behavior.
- **AND** A
  positively incompatible completed tool response MUST stop before ambiguous tool
  dispatch and MUST NOT cause provider redispatch or billing-route fallback.

#### Scenario: Future effort setting
- **WHEN** the provider advertises an unfamiliar effort value
- **THEN** the application preserves it and can send it without requiring a code change.

#### Scenario: Standalone authentication
- **WHEN** Kuru is installed without another agent harness
- **THEN** native browser/device login, credential status and direct authenticated requests work without that harness.

#### Scenario: Invalid callback or cancelled login
- **WHEN** a callback has an invalid state or a pending login is cancelled
- **THEN** Kuru preserves its previous credentials and releases the owned callback resources.

#### Scenario: Concurrent refresh and logout
- **WHEN** requests race token rotation or logout
- **THEN** validated rotation is reused without overwriting a newer login or resurrecting a logged-out session.

#### Scenario: Pending workspace API route
- **WHEN** an unapproved automatic ancestor selects a Responses credential route
- **THEN** login and logout still use their fixed ChatGPT route, while an active Responses status check requires approval; none reads the selected API-key environment value before its applicable preflight permits it.

#### Scenario: Completed incompatible tool response
- **WHEN** a complete native response positively contradicts required tool identity or terminal reconciliation semantics
- **THEN** the connector returns a fixed bounded reason before ToolHost and does not retry or switch authentication routes.

### Requirement: Provider-neutral inference boundary

The application SHALL own peer context and tool execution independently of the provider. Native OpenAI requests MUST use Kuru's existing supplied context and function tools without executing another harness or importing its agent policy. A built-in web fetch MUST remain a Kuru-owned, permission-gated tool and MUST NOT reuse provider or MCP authentication, credentials, request headers, or configured endpoint authority for its own HTTP(S) requests.

#### Scenario: Tool proposal
- **WHEN** a provider returns a tool request
- **THEN** the runtime validates and executes it through Kuru's configured tool host.

#### Scenario: Web fetch has distinct transport authority
- **WHEN** a provider proposes `web_fetch` while provider or MCP credentials and configured headers are present
- **THEN** the tool host applies its own permission and destination policy and does not forward those credentials or headers to the fetched origin.

### Requirement: Explicit bounded tools

Filesystem tools MUST enforce canonical workspace containment and protect instruction/configuration paths. Mutations and shell execution MUST require explicit opt-ins and matching workspace approval when automatic ancestor configuration contributes their effective grant. Shell execution MUST have independent stdout and stderr retention bounds and checked native settlement. Foreground commands MUST have bounded inactivity or an explicit timeout.

#### Scenario: Built-in shell authority
- **WHEN** the shell is enabled
- **THEN** Kuru names the effective profile and describes unrestricted execution as full process authority with access to same-user private state
- **AND** only an independently enforced restrictive profile can claim confinement. Workspace approval alone cannot widen tool roots or protect private state from a process.

#### Scenario: Finite shell environment
- **WHEN** the unrestricted built-in shell starts
- **THEN** The built-in shell MUST receive only this finite inherited compatibility environment when each entry exists. Unix entries are `PATH`, `HOME`, `USER`, `LOGNAME`, `TMPDIR`, `TMP`, `TEMP`, `LANG`, `LC_ALL`, `LC_COLLATE`, `LC_CTYPE`, `LC_MESSAGES`, `LC_MONETARY`, `LC_NUMERIC`, `LC_TIME`, `TZ`, `NO_COLOR`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` and `XDG_RUNTIME_DIR`. Windows entries are that same set plus `USERNAME`, `USERPROFILE`, `HOMEDRIVE`, `HOMEPATH`, `APPDATA`, `LOCALAPPDATA`, `ProgramData`, `ProgramFiles`, `ProgramFiles(x86)`, `ProgramW6432`, `PROCESSOR_ARCHITECTURE`, `PROCESSOR_ARCHITEW6432` and `PATHEXT`, using ordinal case-insensitive names. Windows MUST derive `SystemRoot`, `WINDIR` and `ComSpec` from the native system directory instead of inheriting their values, and MUST use the conventional `.COM;.EXE;.BAT;.CMD` `PATHEXT` only when the parent has none. Case-equivalent duplicates of inherited compatibility names MUST fail deterministically rather than select an ambiguous value. Duplicates of excluded names and native-derived OS path names MUST NOT affect the projection.
- **AND** Every other inherited entry, including provider/authentication values, proxy configuration, SSH-agent handles, arbitrary `KURU_*` entries and shell startup inputs, MUST be absent. `PSModulePath` MUST remain absent so the selected stock Windows PowerShell reconstructs its standard modules. This variable reduction MUST NOT be described as containing the shell's filesystem, process or network authority, and an allowlisted name MUST NOT be treated as proof that its value is nonsecret. Configured stdio MCP inheritance and `McpConfig.env` overrides MUST remain unchanged.

#### Scenario: Reserved Unix worker admission
- **WHEN** Kuru receives a Unix shell invocation
- **THEN** The built-in Unix shell MUST reserve one fixed process-wide retained-owner admission slot before it creates an OS worker or process; no registry, dropped registry, caller, or parent runtime may bypass that shared bound. Capacity exhaustion MUST fail immediately with fixed Kuru-authored text, without a queued waiter, worker, or process. That slot MUST follow the independent owner through its root child, stdout/stderr readers, exact workspace `Directory`, and every unconfirmed cleanup retry; it MUST release exactly once only after a worker terminates before spawning a child or confirmed root reap and group absence.

#### Scenario: Shell progress and time limits
- **WHEN** a foreground shell invocation is accepted
- **THEN** the default MUST detect 30 seconds without progress from acceptance, renewable only on bounded per-stream output and lifecycle milestones
- **AND** an explicit caller timeout MUST remain fixed from acceptance even as output arrives
- **AND** excess output, polling or UI redraws MUST NOT extend either bound

#### Scenario: Settled shell outcomes
- **WHEN** a Unix shell worker reaches a terminal condition
- **THEN** Natural completion MUST require both pipe EOFs and non-reaping root-exit observation, terminate remaining members of the original group before reaping the root, preserve that root's original status, and observe group absence before returning success. Timeout, overflow, read failure, caller loss, parent-runtime loss, and shutdown MUST enter the same owned cleanup path without replacing the primary failure.

#### Scenario: Worker publication order
- **WHEN** a Unix worker resolves its own cleanup attempt
- **THEN** After confirmed cleanup, or after a worker terminates before spawning a child, the worker MUST remove only its own registry reservation before publishing its result to the caller. A spawned worker whose cleanup remains unconfirmed MUST remain registered and retain its admission slot until later confirmation. Its indefinite retained cleanup MUST make one phase-safe existing cleanup observation, then use capped exponential retry intervals before its next actual platform observation; it MUST never abandon confirmed ownership, introduce a give-up deadline, or signal a numeric PID after the owned group’s phase no longer permits it.

#### Scenario: Shell registry shutdown
- **WHEN** the tool host closes
- **THEN** `ToolHost` shutdown MUST close shell registration, request cancellation, and await all registered owners while each makes checked progress while still running MCP cleanup. A bounded unconfirmed result MUST leave the independent worker holding its process, pipe, workspace capability, and admission slot until later reap and absence confirmation; it MUST NOT claim synchronous cleanup. This ownership is limited to the built-in shell and MUST NOT claim control of escaped processes, the memory writer lease, or configured MCP lifecycles.
- **AND** elapsed time alone MUST NOT establish exit or confer signal authority

#### Scenario: Bounded tool projections
- **WHEN** Kuru publishes tool output
- **THEN** Built-in file-read and shell output that exceeds its retained-output budget MUST remain a bounded visible head-and-tail excerpt after recognized-secret projection, rather than fail solely for crossing that retention budget. The excerpt MUST keep UTF-8 boundaries and every visible recognized-secret marker whole. Model-facing tool receipts MUST retain the call ID and valid JSON while applying the same bounded excerpt rule. MCP stdio, HTTP JSON, and SSE framing/parser admission bounds remain separate protocol limits.

#### Scenario: Unix shell admission is process-wide
- **WHEN** independent shell registries retain owners until their shared fixed admission cap is occupied
- **THEN** a later shell request receives the fixed capacity error before a worker or child starts, and no registry can exceed the shared cap.

#### Scenario: Unconfirmed shell ownership retains its slot
- **WHEN** a caller and its registry are dropped after an owned cleanup remains unconfirmed
- **THEN** the retained worker keeps its admission slot and later releases it exactly once only after phase-safe reap and group-absence confirmation.

#### Scenario: Retained shell observations are paced
- **WHEN** cleanup remains unconfirmed after the observer reports stalled cleanup
- **THEN** the worker retains the owned group indefinitely but makes actual phase-safe cleanup observations at capped exponential intervals rather than repeatedly running a short polling window.

#### Scenario: Symlink escape
- **WHEN** a filesystem call follows a workspace symlink outside the root
- **THEN** the operation fails without modifying the outside file.

#### Scenario: Pending shell or write grant
- **WHEN** an automatic ancestor enables shell or writes without matching approval
- **THEN** the tool host neither exposes nor executes that authority.

#### Scenario: Authorized shell receives finite compatibility environment
- **WHEN** an authorized unrestricted built-in shell starts from a parent containing the documented compatibility entries plus fake provider, proxy, SSH-agent, Kuru, loader and startup-injection values
- **THEN** the real child observes the exact applicable compatibility values and none of the other parent entries, while its ordinary cwd, command discovery, output, timeout and cleanup behavior remains available.

#### Scenario: Stock Windows shell uses native baseline
- **WHEN** the built-in shell starts native Windows PowerShell with case-varied environment names, an inherited `PATHEXT` or no `PATHEXT`, and hostile replacements for OS shell paths and `PSModulePath`
- **THEN** it uses the native-derived system paths, preserves the sole inherited `PATHEXT` or the conventional fallback, rejects case-equivalent ambiguity, reconstructs stock modules and receives no `PSModulePath`.

#### Scenario: Configured stdio MCP retains its environment contract
- **WHEN** a configured stdio MCP starts after built-in shell minimization with one fake inherited non-allowlisted sentinel and one explicit `McpConfig.env` override
- **THEN** the MCP child receives both under its existing contract rather than the built-in shell projection.

#### Scenario: Unix root exits with a silent descendant
- **WHEN** both shell pipes close and the root exits while a same-group descendant remains alive
- **THEN** Kuru terminates the remaining group before root reap and returns the exact root status only after group absence is observed.

#### Scenario: Unix shell caller disappears
- **WHEN** a shell call or its parent Tokio runtime disappears after launch
- **THEN** the independent registered owner retains the child, pipes, and workspace capability through bounded cleanup, and `ToolHost` shutdown observes confirmation or reports that ownership remains unconfirmed.

#### Scenario: Unix worker is delayed before launch
- **WHEN** a registered worker is delayed beyond its command and cleanup silence bounds while no child has spawned
- **THEN** the caller returns a fixed bounded cancellation or unconfirmed-cleanup result, and the later worker observes cancellation and starts no child.

#### Scenario: Confirmed worker publication has no stale reservation
- **WHEN** a confirmed Unix shell worker wakes its result receiver while another shell owner remains registered
- **THEN** its own reservation is already absent and the other owner remains registered.

#### Scenario: Unix ownership observation remains interrupted
- **WHEN** repeated bounded `EINTR` leaves an owned root anchored without cleanup progress
- **THEN** the caller receives a fixed unconfirmed result while the registered worker retains ownership, later makes its one destructive transition after a valid observation, and never signals again after that transition starts.

#### Scenario: Oversized built-in shell streams
- **WHEN** shell stdout or stderr exceeds its independent retained-output budget
- **THEN** the completed tool result preserves a marked head and tail for that stream, drains both streams through EOF within the existing operation and cleanup authority, and does not combine their budgets or extend its deadline.

#### Scenario: Tail survives a model receipt boundary
- **WHEN** a projected built-in tool result exceeds the model receipt budget
- **THEN** the receipt remains valid JSON with its original call ID and contains a marked head-and-tail excerpt without a partial recognized-secret marker.

### Requirement: Standard protocol adapters

Kuru SHALL negotiate and call namespaced MCP tools over stdio and Streamable HTTP and communicate over the documented A2A JSON-RPC subset. Automatic ancestor MCP and external-agent configuration MUST receive matching workspace approval before discovery, process creation, connection, advertisement or invocation. MCP close MUST end command admission before publishing confirmed cleanup and return the same confirmed completion on later closes.

#### Scenario: Unresponsive protocol peer
- **WHEN** a protocol peer fails to respond
- **THEN** the call fails within its timeout and the harness remains usable.

#### Scenario: Pending configured transport
- **WHEN** automatic ancestor configuration supplies a stdio MCP, HTTP MCP or
  external agent without matching approval
- **THEN** Kuru starts no stdio child, opens no configured connection, and does
  not advertise the external agent.

#### Scenario: Repeated close after confirmed cleanup
- **WHEN** confirmed MCP cleanup publishes its first close result and a caller
  immediately requests close again
- **THEN** command admission is already closed and the later call returns the
  same confirmed completion without waiting for an abandoned command.

### Requirement: Bounded provider failure diagnostics

Responses completion and model-catalog requests, Responses HTTP-success error
envelopes, and native ChatGPT failed stream events SHALL produce one finite,
Kuru-owned diagnostic class. The application MUST render only fixed Kuru text
and an HTTP status where present; it MUST NOT render provider message, parameter,
header, unknown code/type, endpoint URL/query, or other remote diagnostic text.

#### Scenario: Protect a failed response
- **WHEN** the connector inspects a failed response
- **THEN** inspection MUST stop at 8 KiB or after two seconds with no arriving
  body data. Malformed, oversized or stalled bodies keep a fixed status message.
  Every error-chain element exposed by Display or Debug MUST be sanitized,
  including unexpected HTTP-success status strings. The single rejected-401
  rotation and no-replay-after-partial-completion rules remain in effect.

#### Scenario: Known API model error is redacted
- **WHEN** a Responses completion receives HTTP 400 with `error.code` equal to
  `model_not_found` and a body message containing a fake secret
- **THEN** it reports the fixed selected-model availability/access diagnostic
  with HTTP 400 and no error-chain element contains the secret or model text

#### Scenario: HTTP-success error envelope is redacted
- **WHEN** a Responses completion returns HTTP 200 with a non-null error object
  whose message contains a fake secret
- **THEN** it reports a fixed provider protocol failure and no error-chain
  element contains the message

#### Scenario: Known native failed event is classified
- **WHEN** a successful ChatGPT SSE connection emits a terminal
  `response.failed` event with the observed `server_is_overloaded` code
- **THEN** it reports the fixed overloaded-service diagnostic without accepting
  or replaying the completion

#### Scenario: Unknown native failed event remains bounded
- **WHEN** a successful ChatGPT SSE connection emits a terminal failed event
  with an unrecognized code or type and a fake-secret message
- **THEN** it reports the fixed stream/protocol failure without rendering the
  code, type, message, or secret and without replaying the completion

#### Scenario: Dribbling failed body times out within the operation budget
- **WHEN** a fragmented diagnostic does not supply another byte within the
  two-second read silence window
- **THEN** the connector stops reading and retains the fixed status diagnostic

#### Scenario: Diagnostic body advances across a silence window
- **WHEN** fragments of a valid bounded error arrive less than two seconds apart
- **THEN** the connector reads the entire diagnostic and classifies it without
  exposing remote text, even if its total transfer exceeds two seconds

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

### Requirement: Recognizable-secret tool-result projection

Before returning any built-in, shell or MCP result through `ToolHost::execute`,
the connector SHALL project a finite documented set of recognizable credential
patterns to the exact marker `[REDACTED:recognized-secret]`.

#### Scenario: Project a tool response for an actor
- **WHEN** the tool host prepares result text or diagnostics for consumption
- **THEN** The projection MUST
  cover successful text and typed JSON, useful MCP application-error content and
  every outward tool error Display, alternate Display, Debug and source-chain path. It MUST NOT claim recognition of arbitrary, encoded, split, transformed or future
  secret formats.

#### Scenario: Recognize credentials in results
- **WHEN** the scanner examines tool text or JSON for possible secrets
- **THEN** The finite set MUST include Basic and Bearer Authorization and
  Proxy-Authorization values; bounded local OpenAI, GitHub, Slack, GitLab and AWS
  token heuristics; JWT-shaped three-segment values; URL userinfo for bounded
  RFC-style schemes; supported private-key blocks; and exact contextual sensitive
  field names, including bare `token` and `secret`.
- **AND** JWT recognition MUST require a
  base64url JSON-object header with a nonempty `alg` field and three bounded
  base64url segments; it is a detector, not credential validation. An overlong
  pending recognizable candidate MUST project fail-closed rather than return raw
  buffered text.
- **AND** In typed JSON, an exact contextual or Authorization
  key MUST replace its complete associated value even when that value is non-string,
  while other string keys and values replace only recognized spans. Typed JSON
  MUST remain valid and MUST fail safely rather than overwrite members if projected
  keys collide.
- **AND** Arbitrary text which happens to parse as JSON MUST remain text,
  while bare and matching-quoted contextual/header assignment syntax is still
  recognized.
- **AND** The connector SHALL expose its text and JSON projection operations as pure
  reusable APIs while preserving `ToolHost::execute`'s existing public
  `Result<String>` interface. The projection scanner MUST remain bounded across
  arbitrary byte chunking and replace a recognized span before retained truncation
  can expose a fragment.

#### Scenario: Successful tool content is projected

- **WHEN** an allowed file read, native shell or successful stdio or HTTP MCP
  response contains a supported synthetic credential pattern
- **THEN** `ToolHost::execute` returns the visible marker in place of that
  pattern and returns no raw match through another error or formatting path

#### Scenario: Sensitive typed field is projected

- **WHEN** a typed JSON tool result contains an exact sensitive or Authorization
  key with a string, numeric, boolean, null, array or object value
- **THEN** its whole associated value is the marker, all unrelated structure
  remains semantically unchanged and the serialization is valid JSON

#### Scenario: Quoted contextual text is projected without JSON coercion

- **WHEN** arbitrary text contains a matching-quoted contextual or Authorization
  key and value in JSON-like syntax
- **THEN** only its recognized value span is replaced and the surrounding text
  is not parsed, reordered or reserialized

#### Scenario: Unrecognized ordinary output is preserved

- **WHEN** tool output contains ordinary source text, hashes, UUIDs, model
  names, generic base64, certificates or provider-like strings below documented
  local floors
- **THEN** its unmatched bytes remain identical and Kuru makes no claim that an
  unknown credential shape would be found

#### Scenario: Expanded recognizable forms are projected

- **WHEN** allowed tool text or typed JSON contains a qualifying Slack `xox*`,
  GitLab `glpat-`, JWT-shaped, URL-userinfo, `token=` or `secret=` synthetic value
- **THEN** the returned projection contains the visible marker and no raw matched
  span

#### Scenario: Ordinary near matches remain exact

- **WHEN** tool output contains ordinary dotted identifiers, non-userinfo URLs,
  `tokenize` or `secretary`, an invalid or short JWT-like value, or a short token
  prefix
- **THEN** unmatched bytes remain identical

#### Scenario: Added forms survive streaming boundaries

- **WHEN** each added recognizable form is split at every byte boundary or read
  one byte at a time
- **THEN** streaming projection equals whole-value projection and contains no
  raw matched fragment

### Requirement: Typed tool output and application errors

Tool implementations SHALL retain a private text-versus-JSON result type through
projection while preserving the public `Result<String>` interface. MCP
`isError=true` content MUST remain a useful projected application error and MUST
NOT be reclassified as transport unavailability. Tool transport and protocol
failures MUST retain a typed safe category without parsing formatted text, and
the outward error MUST NOT retain a raw source-chain bypass.

#### Scenario: MCP application error remains useful

- **WHEN** a healthy MCP server returns `isError=true` with ordinary instructions and a supported synthetic credential
- **THEN** the caller receives the useful instructions with the credential replaced and the server is not marked unavailable

#### Scenario: Raw remote failure cannot escape through formatting

- **WHEN** an MCP transport or protocol error contains a supported synthetic credential in its remote detail
- **THEN** Display, alternate Display, Debug and complete source-chain formatting expose only the typed safe category and projected detail

### Requirement: Projection preserves authority and producer bounds

Tool-result projection MUST NOT change tool arguments, file writes, remote
requests, earlier durable history, provider credential stores or environment
selection.

#### Scenario: Enforce producer and projection limits together
- **WHEN** a tool result passes from its producer into a display or prompt
- **THEN** It SHALL preserve the existing per-producer limits: 2 MiB file reads,
  10,000-entry complete file listings, independently bounded 2 MiB shell stdout and
  stderr fields, and bounded MCP messages/responses. It MUST NOT impose a new
  global 2 MiB result limit.
- **AND** Projection allocation and runtime MUST remain bounded
  relative to already-admitted producer input, and redaction MUST occur before any
  truncation or human terminal escaping.

#### Scenario: Write input remains exact

- **WHEN** an authorized file write receives content matching a supported detector
- **THEN** the exact requested bytes are written and only a later returned projection is eligible for filtering

#### Scenario: Combined shell output keeps its current allowance

- **WHEN** shell stdout and stderr each contain an allowed result near their independent existing limits
- **THEN** the complete typed shell result remains successful and projection does not reject it under a new combined 2 MiB limit

#### Scenario: Chunk and EOF boundaries do not leak

- **WHEN** a supported token, contextual value or private-key block crosses any scanner chunk boundary or ends incompletely at EOF
- **THEN** streaming and whole-value projection agree and no recognized fragment is exposed by truncation or finalization

### Requirement: Projected runtime tool authority

Only the projected result or safe projected error SHALL cross from ToolHost into
direct CLI output or runtime tool forwarding. Runtime persistence and subsequent
provider prompts MUST use that same projected value, while prior history and the
tool's source or side-effect data remain unchanged.

#### Scenario: Offer a tool to the model
- **WHEN** Kuru computes which operations an actor may request
- **THEN** Existing context byte limits MAY omit projected content. Tool-specific
  truncation MUST keep retained replacement markers whole and MUST NOT bisect an
  earlier marker when shortening a prefix to fit one. If a complete marker cannot
  fit the available budget, it MUST be wholly omitted with the existing bounded
  truncation indication.
- **AND** Generic chat truncation and legacy tool-history parsing
  semantics MUST remain unchanged.

#### Scenario: Runtime persists the projection

- **WHEN** a real tool turn returns a supported synthetic credential followed by an ordinary completion
- **THEN** the persisted tool message and next provider-facing context contain the same marker, existing activity remains metadata-only, and none contains the raw credential

#### Scenario: Context limit intersects a replacement marker

- **WHEN** a current tool output or older tool message reaches an existing byte limit inside a replacement marker
- **THEN** the retained marker is complete when it fits, otherwise it is wholly omitted with bounded truncation indication; UTF-8 and existing byte limits remain valid, and arbitrary legacy tool text gains no new parsing requirement

### Requirement: Alias-local MCP availability

MCP discovery SHALL validate and publish each configured server alias as one complete unit. Initialization, every catalog page, tool calls, close, and alias-state publication MUST be serialized as logical operations per alias without serializing independent aliases. A failed or cancelled call MUST NOT be automatically resent. A session-bound HTTP 404 MAY restore availability only through fresh, completely validated discovery.

#### Scenario: Alias discovery or dispatch fails

- **WHEN** an alias encounters a start, initialization, catalog transport, pagination, size or schema failure or a call transport or protocol failure after possible dispatch, including caller cancellation, without conclusive evidence supporting continued use of its preceding live catalog
- **THEN** Kuru MUST mark only that alias unavailable, omit its live tools, report fixed alias-specific status and reject use of its previous routes until a complete catalog operation validates and republishes that alias

#### Scenario: One failed alias does not abort the turn

- **WHEN** catalog discovery visits one unavailable server and one healthy server in either configured order
- **THEN** the provider receives built-in and healthy-server tools, receives none from the failed alias, and the runtime records fixed unavailable metadata for that alias outside provider prompts, conversation messages, and authored notes

#### Scenario: Invalid partial catalog is not published

- **WHEN** one alias returns valid pages followed by a malformed, repeated, oversized, or otherwise invalid page
- **THEN** none of that alias's candidate tools becomes advertised or callable and another alias's published routes remain intact

#### Scenario: Ambiguous call is not replayed

- **WHEN** a server receives a tool call and the response fails without recoverable session expiration or the caller disappears before completion
- **THEN** Kuru sends that call at most once, marks the alias unavailable, and rejects another call on its prior route without network or stdin dispatch until explicit successful rediscovery

#### Scenario: Application error keeps the alias healthy

- **WHEN** a server completes a tool call with `isError=true`
- **THEN** Kuru MUST keep the session healthy and return its recognizable-secret-projected useful content and later calls may use the same healthy session

#### Scenario: Expired listing or call

- **WHEN** a listing or call request carrying an MCP session ID receives HTTP 404
- **THEN** Kuru abandons that ID, initializes at most one fresh session without it and restarts the entire filtered listing before publishing routes. A failed call stays failed and later calls can use only newly validated routes.

#### Scenario: Replacement session refused

- **WHEN** initialization or listing fails during session replacement
- **THEN** the alias stays unavailable, the previous routes cannot dispatch and other aliases remain usable

#### Scenario: Refused refresh on an intact session

- **WHEN** an already live alias answers a listing with a matched RPC rejection or invalid listing data, its checked session and authority remain unchanged and every prior route still agrees
- **THEN** Kuru MAY keep the complete previous offer live, report a fixed refresh diagnostic and refuse every newly proposed route until a complete successful listing
- **AND** a credential fault, lost session, broken transport, ambiguous RPC response, cancellation or failed tool dispatch cannot qualify for this exception

### Requirement: Owned MCP stderr diagnostics

A configured stdio MCP session MUST keep one independent connector owner for the native child tree, stdin, stdout, stderr, retained workspace capability, request framing and bounded cleanup. Shutdown MUST close admission, attempt clients concurrently and follow observable progress through confirmation or an explicit unconfirmed result. The independent owner MUST retain authority after caller loss or unconfirmed cleanup until checked settlement.

#### Scenario: Native session startup and loss

- **WHEN** a configured stdio server starts
- **THEN** the owner revalidates the original retained workspace immediately before process creation, continuously drains stderr until EOF or cleanup and survives loss of a request future or its parent asynchronous runtime

#### Scenario: Native closure evidence

- **WHEN** the owner closes a stdio transport
- **THEN** Unix consumes group and root signal authority before exact root reap and performs no destructive numeric signal afterward
- **AND** Windows retains Job ownership through tree quiescence

#### Scenario: Stderr is drained and projected before retention

- **WHEN** a stdio server emits more than the diagnostic limit including a recognizable fake credential split across read boundaries, invalid UTF-8, and terminal controls
- **THEN** the server does not block, the human diagnostic is bounded and escaped with the credential replaced, and no raw captured byte reaches runtime metadata, prompts, memory, errors, or debug formatting
- **AND** Recognizable-secret scanning MUST occur on stderr byte chunks before bounded retention. Only a bounded, terminal-escaped human diagnostic tail with saturating byte-count and truncation metadata MAY reach direct CLI stderr. Runtime events, tool errors, provider prompts, memory, serialization, and ordinary error chains MUST contain fixed Kuru-owned status metadata and MUST NOT contain captured stderr, command, arguments, environment, endpoint, response, or raw process error text.

#### Scenario: Owner survives caller and runtime loss

- **WHEN** a request caller or its parent runtime disappears after possible stdin dispatch while a same-group or Job descendant retains stderr
- **THEN** the independent owner disables the session, drains or closes its pipes, performs bounded native cleanup without stale PID authority, and either confirms quiescence or honestly retains ownership

#### Scenario: Shutdown closes admission once

- **WHEN** shutdown races starting, active, and idle aliases
- **THEN** no new alias is admitted after closure, every already-admitted client receives a cleanup attempt, successful shutdown confirms their cleanup, and stalled handoffs are bounded concurrently without summing per-server waits

#### Scenario: Active cleanup outlives a previous limit

- **WHEN** a close advances through lock acquisition, transport closure, bounded pipe progress or shrinking native membership
- **THEN** Kuru recognizes those transitions and waits for the owner or the checked HTTP close response

#### Scenario: No progress toward settlement

- **WHEN** cleanup remains stalled, including repeated unchanged observations or pipe output beyond the progress bound
- **THEN** Kuru stops waiting for that phase, confirms independent cleanup or reports uncertainty, and never replays the request

### Requirement: Turn cancellation stops dispatch admission

Provider completion, built-in tool, MCP, and outbound A2A dispatch initiated by a turn MUST observe the same explicit cancellation signal before admission and while awaiting a cancellable response. Cancellation MUST NOT replay an ambiguous request. It MUST release logical runtime permits and locks while connector-owned subprocess workers retain responsibility for bounded cleanup and honest unconfirmed state.

#### Scenario: Cancel before dispatch
- **WHEN** cancellation becomes visible before an actor, provider, tool, MCP alias, or A2A request is admitted
- **THEN** that operation sends no request or process input and the next valid operation can proceed.

#### Scenario: Cancel after observed dispatch
- **WHEN** a local fixture observes one provider, shell, MCP, or A2A dispatch before cancellation
- **THEN** Kuru sends it at most once, records the turn as interrupted and possibly dispatched, and leaves any process cleanup with its existing retained owner.

#### Scenario: Accepted memory operation during cancellation
- **WHEN** a cognitive state or note mutation is accepted before cancellation is observed
- **THEN** the mutation is completed or reconciled before interruption is recorded and a later mutation begins.

### Requirement: Typed retry observation

Provider retry handling SHALL emit only literal operation category, attempt, safe status classification, delay or exhaustion outcome, and elapsed time to the application's operational tracing target. It MUST NOT emit request payloads, headers, endpoints, provider diagnostic text, or error chains.

#### Scenario: Retryable rejection
- **WHEN** a retryable provider rejection schedules a later attempt
- **THEN** the diagnostic observation identifies the typed retry outcome without admitting remote text.

### Requirement: Bounded built-in shell operational diagnostics

When an authorized built-in shell cannot complete its normal capture and
cleanup flow, the connector SHALL return one finite Kuru-authored operational
category and a bounded recognizable-secret-projected stderr diagnostic on both
Unix and Windows.

#### Scenario: Report a shell operation
- **WHEN** the built-in shell collects output, exit status or a failure
- **THEN** The public diagnostic MUST contain no command, arguments,
  stdout, native process observation, raw error/cleanup text, or source chain.
- **AND** It MUST expose an EOF-complete stderr stream only after streaming projection and
  the existing 4 KiB diagnostic bound; a stream that has not reached EOF MUST be
  rendered as the fixed explicit pending-EOF state and MUST NOT expose its partial
  bytes. The outward error MUST retain no raw source-chain bypass under Display,
  alternate Display, or Debug formatting.
- **AND** A child whose root status and both output streams have completed successfully
  MUST retain the existing structured shell JSON result, including its original
  nonzero exit status, stdout, and stderr. Shell operational diagnostics MUST
  NOT change Unix retained-owner admission, process-group cleanup/reap authority,
  or Windows process/pipe ownership.

#### Scenario: Incomplete stderr after timeout

- **WHEN** an authorized built-in shell times out while its stderr pipe remains open after emitting a fake recognizable credential
- **THEN** its public error has the fixed timeout category and pending-EOF state, and no rendering or source-chain element contains the command, credential, partial stderr, stdout, or raw cleanup detail.

#### Scenario: Complete stderr before operational failure

- **WHEN** an authorized built-in shell reaches stderr EOF containing a fake recognizable credential before a later operational failure
- **THEN** its public error contains the same cross-platform category grammar and a 4 KiB-bounded redacted stderr excerpt with no raw matched credential.

#### Scenario: Completed nonzero shell exit

- **WHEN** an authorized built-in shell exits nonzero after both output streams reach EOF and cleanup is confirmed
- **THEN** it returns the existing structured JSON result with `success` false and its original exit code rather than an operational diagnostic.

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

### Requirement: Canonical bounded provider streaming

Providers SHALL implement a normalized stream with text/refusal deltas, explicitly
visible reasoning-summary deltas, tool-argument fragments, usage observations and
terminal completion or failure.

#### Scenario: Read provider updates
- **WHEN** an inference connector processes a streaming response
- **THEN** `complete` SHALL collect that same stream through
  an async fallible sink, without a separate inference implementation or recursively
  defined defaults. Only a validated successful terminal completion SHALL authorize
  tool calls or a durable assistant message.
- **AND** A missing success terminal, terminal
  failure, multiple delivered terminals, or events delivered after a terminal MUST
  fail collection. Transport and sink errors MUST propagate without accepting a
  partial completion.
- **AND** Usage MUST preserve missing versus explicit zero values;
  terminal reported components take precedence, with earlier observed components
  retained when the terminal omits them.

#### Scenario: Completion and streaming agree

- **WHEN** a deterministic provider emits deltas followed by a typed completion
- **THEN** streaming and completion collection produce the same ordered blocks,
  call IDs, usage and stop reason through the same inference path.

#### Scenario: Incomplete stream

- **WHEN** a request ends before a successful terminal, reports terminal failure,
  or its sink fails
- **THEN** no partial tool call or assistant completion is authorized and any usage
  reported before failure has been offered to the awaited observer.

#### Scenario: Partial usage

- **WHEN** cached-input or reasoning-output counts are absent or explicitly zero
- **THEN** collection preserves that distinction without adding those subsets to
  input/output totals or inventing terminal observations.

### Requirement: Native SSE reconciliation and continuation privacy

Both native OpenAI routes SHALL stream bounded SSE while retaining current wire,
event, line, retained-response and time limits.

#### Scenario: Reconcile received events with the final response
- **WHEN** the native connector consumes a server-sent event stream
- **THEN** The native parser SHALL reconcile
  observed text, refusal, visible-summary and function-argument fragments using raw
  item identities and indexes before flattening terminal output into typed blocks. Raw item IDs MUST NOT be confused with tool call IDs, and raw output indexes MUST
  NOT be interpreted as flattened block positions. Terminal-only success SHALL be
  valid.
- **AND** Conflicting identities, invalid completed argument JSON and unmatched
  observed fragments MUST fail before tool authorization. The parser MUST reject
  duplicate terminal frames already buffered before settlement, then settle without
  waiting indefinitely for EOF.
- **AND** Native encrypted reasoning and pending continuation
  MUST remain actor-private and MUST NOT enter normalized events or public previews.

#### Scenario: Chunked native reply

- **WHEN** either native route splits UTF-8, multiline SSE, text/refusal or tool
  JSON across chunks and includes opaque reasoning before final tool output
- **THEN** visible deltas arrive before terminal completion, native identities
  reconcile correctly, and only final valid typed calls can execute.

#### Scenario: Full terminal without deltas

- **WHEN** a native stream provides a complete terminal response without prior
  fragments or done events for every output item
- **THEN** collection succeeds without imposing unsupported event choreography.

#### Scenario: Conflicting or interrupted wire data

- **WHEN** buffered terminal records conflict, observed fragments disagree with
  final native output, limits are exceeded, or cancellation interrupts streaming
- **THEN** collection fails or cancels with no partial tool dispatch and no native
  continuation leakage.

### Requirement: Deterministic effect-bound tool decisions

Kuru SHALL evaluate bounded permission rules against the actual validated invocation at `ToolHost::execute` and before runtime outbound `a2a_send`.

#### Scenario: Determine the permission for the actual operation
- **WHEN** the tool host evaluates an invocation against the effective rules
- **THEN** Selectors SHALL identify native tool names, MCP alias plus original tool name, or configured outbound A2A alias rather than provider-facing hashed names or descriptions. Optional file patterns SHALL match normalized, anchored project-relative targets only; absolute or traversing patterns MUST be rejected.
- **AND** Any matching deny SHALL win over matching ask, which SHALL win over matching allow, independent of rule order. With no matching rule, ordinary read/list tools and configured MCP/A2A calls SHALL retain their post-trust allow behavior; legacy `allow_write` and `allow_shell` true SHALL allow their respective calls, and false SHALL require approval.
- **AND** Ask-capable tools SHALL remain discoverable. Neither discovery nor a direct caller MAY bypass execution-time evaluation, the workspace root, protected paths, or trust preflight.

#### Scenario: Deny wins over grants and rule order
- **WHEN** an invocation matches deny, ask and allow rules in any order and a prior grant exists
- **THEN** Kuru returns a typed denied result and performs no external effect.

#### Scenario: Legacy false requests approval
- **WHEN** a validated write or shell call has no matching explicit rule and its legacy boolean is false
- **THEN** an attached foreground caller may request approval, while an unattended caller receives a typed permission-required refusal before dispatch.

#### Scenario: Direct and routed tools share the gate
- **WHEN** the same native, MCP or outbound A2A invocation is submitted through direct CLI or a model tool call
- **THEN** its effective rule and grant decision is the same; configured MCP startup still requires its separate workspace trust preflight.

#### Scenario: File matching cannot widen authority
- **WHEN** a file operation targets a checked path containing glob metacharacters or a path outside the checked workspace
- **THEN** exact-file grants treat the metacharacters literally, and neither a pattern nor a grant can authorize an outside or protected path.

### Requirement: Checked and revocable tool grants

An approval request SHALL bind the immutable tool identity, validated target, full arguments, retained workspace identity and effective authority context, while its bounded redacted display SHALL be separate from that authorization identity.

#### Scenario: Use a remembered decision
- **WHEN** the permission service creates, checks or revokes a tool grant
- **THEN** Kuru SHALL revalidate the retained root immediately before dispatch.
- **AND** Once approval SHALL cover only that exact invocation; session approval SHALL cover the displayed exact-file or whole-tool scope only for the running session; always approval SHALL persist that scope in checked private Kuru state, bound to native root identity, complete reviewed manifest and effective permission/tool-route context.
- **AND** A matching explicit deny MUST remain effective despite any grant. Grant-store failure, cancellation, a closed approval surface, or an unanswered request MUST NOT authorize dispatch. The connector service and runtime outbound A2A path SHALL return a typed permission-required denial when no attached foreground surface can resolve an ask.
- **AND** Session and always grants SHALL be revocable; uncertain dispatch MUST NOT preserve a once grant for replay.

#### Scenario: Changed invocation cannot consume once approval
- **WHEN** a once approval was issued for one exact invocation and arguments, target, workspace identity or route change before execution
- **THEN** the changed operation receives a fresh decision and the old approval produces no effect.

#### Scenario: Persistent grant loses authority context
- **WHEN** a saved always grant is reopened after its reviewed manifest or effective MCP/A2A route changes
- **THEN** it no longer authorizes a call, and no raw command, argument or credential is needed in the grant record.

#### Scenario: No foreground decision is available
- **WHEN** an ask decision occurs in direct CLI, unattended A2A, dreaming or a closed/cancelled foreground interaction
- **THEN** it settles promptly as a typed permission-required refusal with no tool, process, file or network effect.

### Requirement: Preflight the effective provider request

The connector SHALL expose one pre-dispatch hook after selected input, eligible historical items and actor-local pending continuation are assembled. It SHALL provide non-content measurements and the selected fit policy and MAY return a typed `ContextTooLarge` refusal. Check final fit at that construction boundary before HTTP on every attempt. Preserve actor-private pending bytes under lock, ordered results and the independent transport limit.

#### Scenario: Two-call continuation

- **WHEN** two tool results complete one pending native call batch containing opaque reasoning
- **THEN** preflight measures the exact continued request and rejects an oversized mandatory chain before HTTP
- **AND** no preflight measurement emits opaque content to runtime, trace, journal or UI

### Requirement: Ordered fallible usage observation

The provider stream SHALL offer each usage observation to an awaited, fallible sink in local sequence order, including reports preceding terminal error. The final terminal report SHALL remain distinguishable from earlier observations and preserve absent versus explicit zero components. If the sink rejects durability, provider collection MUST fail instead of acknowledging usage and continuing with unaccounted work.

#### Scenario: Usage before stream failure
- **WHEN** a native stream emits partial usage followed by a terminal failure
- **THEN** the usage observer receives the partial report before failure, while no partial assistant completion or tool call is authorized.

### Requirement: Native search permission and result projection

The provider-facing native tool catalog SHALL expose checked `grep`, `glob`,
and paged `file_read` definitions with bounded argument schemas.

#### Scenario: Expose a native search operation
- **WHEN** the tool host evaluates search authority or projects its results
- **THEN** Search SHALL
  first honor the native selector's catalog gate, then evaluate every discovered
  effective target using its canonical project-relative spelling. It SHALL not
  request or grant a search root or subtree as an authority target. A broad search
  request SHALL NOT expose a target denied by a more-specific rule.
- **AND** Successful and failed results SHALL pass through the existing redaction and
  bounded model-receipt projection boundary.

#### Scenario: Broad grep cannot bypass a file denial
- **WHEN** grep is allowed for a requested subtree but a descendant file has a
  matching deny rule
- **THEN** the descendant is omitted without its path, contents, or matching
  line being returned.

### Requirement: Checked target admission before nested instruction exposure

For prompt-bearing actor turns, Kuru SHALL identify each native file target through its existing checked workspace path and exact permission decision before that target can trigger nested instruction capture. Direct `tool` CLI calls and non-prompt inspection SHALL retain their existing permission behavior without activating instruction authority. A checked path that changes across a foreground permission or trust wait MUST NOT be dispatched under the prior decision.

#### Scenario: Direct file call is denied
- **WHEN** an actor's `file_read` target is denied by its effective rule
- **THEN** no instruction tree at that target is activated and no file content is returned.

#### Scenario: Direct CLI tool inspection
- **WHEN** `kuru tool file_read` is invoked without a prompt-bearing runtime
- **THEN** its file permission is evaluated normally but nested project instructions are not consumed.

### Requirement: Bounded search candidate instruction admission

Native `grep` and `glob` SHALL form a bounded checked candidate set, apply each candidate's exact permission decision, then derive applicable nested instruction authority only from allowed candidates before exposing any candidate path, match, or content to an actor.

#### Scenario: Admit candidate paths for search
- **WHEN** a search can reach files governed by project instructions
- **THEN** Permission-denied candidates SHALL NOT activate their instruction trees. Search SHALL preserve its independent hidden and ignore behavior and existing result and traversal limits, and SHALL report candidates or branches omitted by limits or failed review truthfully rather than silently returning a partial result as complete.
- **AND** A trust refusal or required headless review SHALL prevent exposure of the affected candidate results without broadening permission to a subtree.

#### Scenario: Mixed allowed and denied search candidates
- **WHEN** a bounded search sees authorized `src/a.rs` and denied `secret/b.rs`, each with a different nested instruction file
- **THEN** only the authorized path's instruction ancestry is eligible for review and activation, and the denied candidate contributes no path, match, content, or instruction authority.

#### Scenario: Candidate limit before review
- **WHEN** traversal reaches the existing candidate cap before covering the full requested search
- **THEN** Kuru reports the scan limit and reviews only the checked, allowed candidates actually admitted, without suggesting the result or instruction coverage is complete.

### Requirement: Native file mutations use durable checkpoints

The native ToolHost SHALL admit `file_write`, `file_edit` and `file_delete` only with a project-bound private checkpoint store, after the existing exact-file permission, root containment, protected-path and instruction-activation decisions. It MUST retain those decisions through final target revalidation and report any checkpoint or file-publication uncertainty without treating shell or MCP effects as covered.

#### Scenario: No checkpoint store
- **WHEN** a host has no usable private checkpoint store for a write-capable native file call
- **THEN** that call is not advertised or executed as a recoverable file mutation.

#### Scenario: Denied file mutation
- **WHEN** the exact target's file permission is denied or nested instructions require a replan
- **THEN** no target bytes or checkpoint publication is performed for the stale call.

### Requirement: Checked independent native read admission

The ToolHost SHALL expose a narrow classification and checked admission/execution boundary for native `file_read`, `file_list`, `grep`, `glob` and `web_fetch`.

#### Scenario: Check a proposed parallel read
- **WHEN** the runtime determines whether a read can join other independent operations
- **THEN** An admitted read MUST bind the exact arguments, selected permission, retained native target identity and reviewed workspace/instruction context; search MUST bind only its bounded, individually allowed candidate set.
- **AND** Retained native capabilities MUST have one ToolHost-wide resource bound across all prepared calls; a call that cannot reserve its complete capture SHALL release partial captures and use the ordinary serial path without truncating its normal candidate set or result.
- **AND** A fresh foreground or request-bound Once answer and any newly activated instructions SHALL be reported as a serial boundary, never converted into a transferable approval. Checked execution SHALL preserve the existing output, omissions, redaction, destination policy and no-replay semantics of the corresponding ordinary tool call.
- **AND** Other tools SHALL have no parallel admission through this boundary.

#### Scenario: Read classification does not grant authority

- **WHEN** a model proposes an eligible read that is denied, requires review or changes checked target before execution
- **THEN** classification gives it no extra permission, no denied candidate is exposed, and checked execution refuses or requires the existing review path before effect

#### Scenario: Bound fetches remain isolated

- **WHEN** two already-authorized `web_fetch` calls run concurrently
- **THEN** each uses its own request, redirect and connection-time destination checks, bounded response handling and cancellation, without shared provider or MCP credentials

#### Scenario: Native identity capture exceeds the prepared-call budget

- **WHEN** one search or the accumulated prepared wave cannot retain every checked target identity within the ToolHost handle bound
- **THEN** partial captures are released and that call executes through the ordinary serial path with its existing search limits and complete bounded result

### Requirement: MCP catalog metadata is not tool authority

Kuru SHALL filter MCP tools by their original server names before provider exposure and SHALL create executable routes only from a current successful discovery of an enabled alias. A provider-visible cached entry MUST be identified as stale and MUST fail execution without dispatch. Every live MCP call MUST continue through the existing stable selector and permission evaluator after route resolution.

#### Scenario: Provider proposes a stale cached tool
- **WHEN** a provider proposes a tool that is present only in a valid stale catalog
- **THEN** Kuru returns a bounded unavailable-route result without contacting the server, consuming a grant, or treating cache metadata as an execution decision

#### Scenario: Filtered live tool is invoked
- **WHEN** a permitted original MCP tool survives current allow and deny filtering and a provider proposes its projected name
- **THEN** Kuru resolves the stable alias and original tool name, evaluates the ordinary permission decision, and dispatches through the current live session exactly once

#### Scenario: Disabled or denied stale tool is proposed
- **WHEN** a previously cached tool is disabled or denied by the current configuration
- **THEN** Kuru neither exposes nor routes it even if its old metadata remains on disk

### Requirement: Hooked tools retain final-operation authority and settled results

For each admitted provider tool call, Kuru SHALL preserve its original call identity while applying any configured pre-tool chain before dispatch and any post-tool chain after immutable settlement.

#### Scenario: Resolve a tool with lifecycle hooks
- **WHEN** a hook participates in the evaluation or observation of a tool call
- **THEN** The final rewritten name and arguments MUST be decoded and rerun through the existing schema, budget, containment, permission, and execution checks. A pre-hook denial or failure MUST settle the call without executing it. A post-hook denial, failure, or annotation MUST leave the actual tool result, effect, receipt, usage, and settled observation unchanged.
- **AND** Raw hook command details, stdout, stderr, and unrelated credentials MUST NOT enter provider-visible tool results.
- **AND** For dream `dream_suggest` calls, the authored proposal cap MUST be enforced before hook admission. A rewritten call MUST pass the dream-only tool name and proposal validators; it MUST NOT gain ordinary file, shell, MCP, or external-agent authority.
- **AND** Its receipt and any post annotation MUST remain in the same candidate actor view, with abandonment removing both from live memory.

#### Scenario: Rewrite changes tool class

- **WHEN** a pre-tool hook rewrites a permitted read proposal into a shell or mutation proposal without its required grant
- **THEN** Kuru refuses the final operation before process or filesystem effect and settles the original call ID once

#### Scenario: Post annotation accompanies exact result

- **WHEN** a post-tool hook returns a valid visible annotation after a successful read
- **THEN** the provider receives the original result and separately identified fitted annotation under the same call identity, without a second tool effect

### Requirement: Completion progress and silence bounds

An accepted completion SHALL have no total time limit. Responses streams MUST fail after 300 seconds without a wire chunk. Turn and compaction model calls MUST each fail after 300 seconds without a provider event, including for providers outside the connector's HTTP client. Event forwarding MUST preserve order and content. Nothing in this rule relaxes cancellation, parser bounds or deterministic usage budgets.

#### Scenario: Track provider progress
- **WHEN** a provider emits events during a turn or compaction
- **THEN** every event restarts the silence window. Time spent forwarding events to an observer never counts as provider silence. A provider failure is returned unchanged.

#### Scenario: Completion streaming past three minutes
- **WHEN** a provider delivers events at intervals shorter than the silence budget for longer than 180 seconds and then completes
- **THEN** the turn or compaction model call succeeds and its observers receive every event unchanged

#### Scenario: Completion streaming past ten minutes
- **WHEN** an API-key or subscription response streams for longer than 600 seconds with ongoing provider events and then completes
- **THEN** the connector returns its validated answer without interrupting the stream or sending a new request

#### Scenario: Provider falls silent
- **WHEN** a provider delivers an event and then none for the silence budget
- **THEN** the model call fails one silence budget after that event with a typed failure naming the call and the absence of provider progress

#### Scenario: Stream that never settles
- **WHEN** a provider keeps delivering events within the silence budget but never completes and the caller cancels
- **THEN** cancellation stops the call without waiting for silence or replaying the request

### Requirement: Separate chunk-safe partial shell presentation

An admitted shell call MAY expose a separately bounded partial preview consisting only of bytes already released by the existing stateful redaction scanner. Preview capture SHALL preserve scanner state across pipe reads, bound head/tail and aggregate retained updates, coalesce without blocking process output drainage, and visibly mark truncation or omitted updates.

#### Scenario: Stream a redacted shell preview
- **WHEN** a shell invocation exposes partial output while it runs
- **THEN** It SHALL NOT finalize incomplete scanner input, independently reproject raw read chunks or expose private operational diagnostics before their existing EOF boundary. Preview consumption SHALL NOT change tool output, exit classification, permission, process registration, cancellation, EOF or owned cleanup behavior.

#### Scenario: Recognized secret split across pipe reads
- **WHEN** a recognized credential spans multiple reads while a card is visible
- **THEN** no partial or settled frame exposes any unsafe secret fragment.

#### Scenario: Slow or absent preview consumer
- **WHEN** a consumer lags or disconnects while shell output continues
- **THEN** output drainage and owned cleanup remain independent, presentation storage stays bounded and omissions are visible.

#### Scenario: Incomplete timeout diagnostic
- **WHEN** timeout cleanup has not observed stderr EOF
- **THEN** the operational diagnostic retains its existing pending-EOF contract even when a separate safe partial card preview exists.

### Requirement: Request-scoped MCP event stream recovery

For handshake revisions Kuru SHALL accept empty priming events and resume an interrupted Streamable HTTP response by GET to the same endpoint with the latest committed `Last-Event-ID`, authorization, static, session and version headers. Kuru MUST NOT follow redirects, repeat the originating POST or increase the response byte limit across reconnects. Retry waits MUST honor server milliseconds, remain cancellable and stop after three consecutive GETs without cursor progress.

#### Scenario: Primed tool response disconnects

- **WHEN** a handshake server disconnects after a completed event ID and before the matching response
- **THEN** Kuru waits only the requested retry interval, resumes with the committed cursor, answers server requests as before, and returns the matching result after exactly one tool POST

#### Scenario: Cursor cannot advance

- **WHEN** the stream ends without a usable cursor, exhausts resume attempts, exceeds the shared byte limit or is cancelled
- **THEN** recovery ends with no further request and no replay of the originating operation

#### Scenario: The endpoint replays earlier events

- **WHEN** a resumed body ends at a cursor already used for this response, even after several intermediate events
- **THEN** Kuru counts that GET toward the stall limit and resets the count only for a previously unused resume cursor

### Requirement: Progress-aware outbound protocol I/O

MCP and outbound A2A requests SHALL end on completion, failure, cancellation or lost progress. Kuru MUST detect stalled setup, response reads and MCP pipe writes without imposing a total request time. Existing request identities, byte limits, alias isolation, cancellation and uncertainty rules MUST survive every wait.

#### Scenario: Response exceeds the silence interval in total

- **WHEN** HTTP body chunks or parts of a stdio frame arrive with each gap inside the inactivity allowance
- **THEN** Kuru accepts the bounded response even after the previous total limit

#### Scenario: An operation stalls

- **WHEN** dispatch or response data stops progressing
- **THEN** Kuru ends the stalled operation without treating an unconfirmed effect as absent or replaying its dispatch

#### Scenario: A server reports progress without completing

- **WHEN** an MCP peer keeps sending side messages without a matching result
- **THEN** the exchange remains bounded by the protocol's existing response bytes or side-message count and can still be cancelled

### Requirement: Native ChatGPT logout reports remote and local outcomes

Kuru SHALL serialize sign-out with credential publication and attempt exactly one revocation of the latest stored refresh token with the fixed ChatGPT client at the fixed issuer before clearing local credentials. It MUST disable redirects and retries, bound receipt processing and keep all secret and remote text out of results and diagnostics.

#### Scenario: Sign out of the ChatGPT account
- **WHEN** Kuru receives a sign-out request
- **THEN** an absent grant SHALL make no HTTP request.
- **AND** Local sign-out SHALL retain its revision fence for every remote outcome, including cancellation.
- **AND** The command MUST distinguish local failure from provider refusal or uncertainty and MUST NOT affect API keys, MCP credentials or other applications' stores.

#### Scenario: Rotation settles first
- **WHEN** logout arrives during a successful refresh
- **THEN** the connector sends the rotated refresh token once, publishes the local sign-out revision under the same lease, and reports a complete successful response as an acknowledgement only.

#### Scenario: Unconfirmed revocation
- **WHEN** the issuer refuses, the reply cannot be completed, the attempt is cancelled or rotation was left pending
- **THEN** local sign-out still completes and the result distinguishes a definite refusal from an unknown outcome, without claiming invalidation or replaying the request.

#### Scenario: No local grant
- **WHEN** logout runs with no stored session, including during a first login
- **THEN** the command reports there was nothing to revoke, sends nothing and invalidates the pending login.

#### Scenario: Local failure
- **WHEN** the connector cannot establish local sign-out
- **THEN** the command reports failure without claiming the local grant is gone or exposing its contents.

### Requirement: Bounded actor tool results

Every tool result and error delivered to a part SHALL use a single byte allowance after credential projection. Cuts MUST report omitted amounts, keep UTF-8 and redaction markers whole and preserve structured status, exit and paging fields. Shortened text SHALL keep its head and tail. Producer safety limits and protocol rejections SHALL remain independent.

#### Scenario: Structured and plain results cross the allowance

- **WHEN** a built-in, cognitive, peer or MCP result exceeds its allowance
- **THEN** the part receives a bounded result with an omission count, complete text boundaries and valid JSON for structured results, and the corresponding hook receives only bounded projected data

#### Scenario: A producer reaches its safety limit

- **WHEN** a file, shell stream or web body reaches its capture limit or an MCP record exceeds its hard limit
- **THEN** Kuru identifies capture loss before any actor cut or rejects the oversized protocol record without offering it for recovery

### Requirement: Private recovery during an open session

A part SHALL be able to read omitted, redacted output of an effectful tool using bounded pages during the current session, subject to bounded retention. Recovery MUST NOT repeat the effect, restore secrets, expose the payload to another part, hooks or the public transcript, or persist the retained data. Evicted and foreign references SHALL be unavailable.

#### Scenario: Read a shell or MCP result

- **WHEN** the calling part follows a retained result reference
- **THEN** the live continuation receives a page of the projected result with a byte cursor, and the private receipt and post-tool hook retain only page metadata

#### Scenario: Session or reader changes

- **WHEN** another part requests a result or the caller switches or closes its session
- **THEN** the result cannot be read from that other part, session or a later reopen

### Requirement: Cancellable direct user shell

A direct composer command SHALL execute through the existing shell authority, native launch, finite environment, closed input, bounded capture and recognizable-secret projection. The direct operation MUST skip actor hooks. Cancellation SHALL preserve native ownership through cleanup and surface uncertainty without replay.

#### Scenario: Deny or ask

- **WHEN** policy denies a typed command
- **THEN** no prompt or process appears. An unresolved ask offers the usual once, session, always or deny choices and refusal or cancellation executes nothing.

#### Scenario: One-time decision

- **WHEN** the person allows one typed command once
- **THEN** only that command is authorized. A later actor call has to satisfy its own policy check.

#### Scenario: Captured native execution

- **WHEN** the shell reads stdin, inspects its environment or exits unsuccessfully
- **THEN** stdin is closed, unrelated variables stay absent, Windows uses the built-in stock shell protections and bounded redacted output and exit status return.

#### Scenario: Cancel while running

- **WHEN** cancellation or driver loss wins while the process is active
- **THEN** the owned Unix group or Windows Job is stopped and checked. The invocation retains its lease through cleanup and never signals from a stale numeric identity.

### Requirement: Native authorization and transfer progress

Native authentication SHALL distinguish waiting for valid authorization, the permission to dispatch a refresh, and lack of transport progress. Once a request is admitted, crossing an earlier deadline MUST NOT by itself lose a progressing bounded response or abandon an accepted rotation.

#### Scenario: Accepted authorization
- **WHEN** a valid browser callback arrives or an authorized device poll begins within its grant
- **THEN** exchange and publication may finish after the waiting window, subject to cancellation and the existing identity and revision checks
- **AND** malformed callbacks do not extend that window and no new poll starts after device expiry

#### Scenario: Owned rotation
- **WHEN** a refresh starts within its absolute permission and the issuer sends bounded data across the end of that permission
- **THEN** the owner reads through completion or lost progress and reconciles under the lease
- **AND** expiry never permits another refresh send and lost responses never authorize replay

#### Scenario: Stalled issuer
- **WHEN** an authentication endpoint stops sending headers or body data
- **THEN** missing progress still ends the wait without exposing secrets or switching providers

### Requirement: Checked subscription destination for project context

Before sending existing project context to a new ChatGPT account Kuru SHALL require explicit affirmative terminal review once per canonical project, physical store and destination. Only a verified unused project MAY establish an initial destination without a prior approval. Persist only opaque project-bound evidence outside conversation data. Authentication and model listing MUST remain separate from content authorization.

#### Scenario: Reopen, resume or fork
- **WHEN** a project already has memory, including a pre-upgrade store, and opens under an unrecognized account
- **THEN** the conversation stays readable and no content reaches the provider before confirmation. Declining preserves that state. Accepting continues the session and authorizes later sessions in this store under this account.

#### Scenario: Replaced store or ambiguous start
- **WHEN** a store was restored, remapped, already exists without reliable destination evidence, or another writer has consumed first-use eligibility
- **THEN** Kuru cannot infer prior approval from the current login, session labels or imported history.

#### Scenario: Idle login change
- **WHEN** the user renews their login
- **THEN** the connector can bind the checked new session only between requests. Same-account renewal keeps the conversation usable. A changed or superseded login cannot carry pending requests, authorize another account or fall back to API keys.

### Requirement: Authority of tools served by Kuru

Inbound MCP calls MUST use their own typed selector and the shared authority, permission and grant service. An unmatched served action SHALL ask. Discovery SHALL omit a denied action. Every call MUST authorize before reaching memory, and a client MUST NOT approve its own request.

#### Scenario: Unattended caller without permission

- **WHEN** a listed tool has no matching permission or saved grant
- **THEN** the unattended call returns a structured permission-required result with the relevant selector and leaves project state unchanged

#### Scenario: Previously authorized caller

- **WHEN** an ask is covered by an applicable grant
- **THEN** execution can proceed under that binding unless an explicit deny applies

#### Scenario: Untrusted project

- **WHEN** applicable ancestor authority has not been reviewed for this workspace
- **THEN** preflight blocks configured access before the server accepts requests

### Requirement: Authenticated A2A routes

An authorized A2A call SHALL validate the configured agent's public card before sending a message. The connector MUST restrict credentials to the reviewed interface, refuse redirects and prevent reflected secrets and raw diagnostics from reaching any projected result. A failed negotiation MUST NOT be treated as an uncertain message send.

#### Scenario: Compatible configured interface

- **WHEN** a public card describes the exact reviewed endpoint with compatible A2A 1.0 JSON-RPC, text modes, capabilities and static security
- **THEN** Kuru sends the scoped headers only to the configured endpoint
- **AND** the message carries only the actor's explicit text and protocol fields

#### Scenario: Incompatible or untrusted card

- **WHEN** a peer advertises only a different URL, version, binding, content mode or unsupported security, requires a missing credential, or attempts a redirect
- **THEN** Kuru refuses the affected request without sharing text or forwarding credentials to any new destination

#### Scenario: Private errors and external content

- **WHEN** a peer rejects authentication, returns a malformed or non-text result, reflects a credential, or a local turn fails
- **THEN** Kuru exposes a safe category or an explicit omission
- **AND** neither raw peer diagnostics nor private local provider errors reach protocol callers or tool records.

### Requirement: Checked outbound A2A task streams

A permitted A2A call SHALL use streaming when negotiated and preserve direct text interoperability otherwise. Kuru MUST consume only a confirmed answer or explicit task outcome. Recovery and cancellation MUST stay on the reviewed alias, credentials, caller context and verified task. A transport loss MUST NOT trigger another send. Missing or contradictory evidence MUST preserve uncertainty.

#### Scenario: A streaming peer responds

- **WHEN** a negotiated peer sends fragmented JSON-RPC events
- **THEN** the caller gets one bounded authoritative answer with supported text and explicit non-text omissions. No provisional text or reflected credential enters a receipt.

#### Scenario: An acknowledged stream ends early

- **WHEN** a stream drops after naming an active task
- **THEN** the connector can resubscribe and read that task within a finite recovery path. It never repeats the original SendStreamingMessage or follows a peer-provided address.

#### Scenario: A first acknowledgement is missing

- **WHEN** no task address arrived before a stream was lost
- **THEN** Kuru can list only the caller's context and requires one unambiguous match for the exact originating message. An incomplete, foreign, missing or conflicting result cannot grant authority.

#### Scenario: A turn is cancelled

- **WHEN** a running turn is cancelled after proving an active remote task
- **THEN** the connector stops the stream and awaits one scoped cancellation attempt. Unconfirmed outcomes, changed workspace and unknown tasks cannot be treated as delivery failures safe to retry.

#### Scenario: Authenticated native federation

- **WHEN** a configured Kuru part sends to a streaming Kuru peer
- **THEN** the peer receives one explicit text message with an approved bearer. Missing or wrong credentials yield no remote turn and no credential appears in local records.

### Requirement: Live MCP notification handling

Kuru SHALL consume stdio notifications during and between operations and Streamable HTTP notifications as response events arrive. Notifications MUST NOT accumulate in an unconsumed connection queue. A tool call SHALL request progress with a distinct token. Only increasing progress for that active token can advance its preview. Existing ownership, cancellation, loss-of-progress and sampling-refusal boundaries MUST remain intact.

#### Scenario: A noisy connection stays usable

- **WHEN** a peer sends more notifications than the former queue capacity across one connection and asks for sampling
- **THEN** the client consumes or discards each notification, refuses sampling, and finishes the next valid operation without borrowing another alias's authority.

#### Scenario: Only matching work advances

- **WHEN** progress with old, unrelated or repeated tokens or values arrives alongside increasing progress for the current tool
- **THEN** only current increasing updates advance its preview. Continuing progress can outlive an idle interval and a silent peer still times out without replaying the tool.

### Requirement: Reviewed MCP roots

For a negotiated version with roots, the client SHALL answer an associated `roots/list` request with only the reviewed workspace as a file URI. A workspace within Kuru's private state MUST yield no roots. Standalone requests and sampling MUST NOT expose root or model data. A root conveys no additional local tool permissions.

#### Scenario: Associated request

- **WHEN** a trusted stdio or HTTP server asks for roots while fulfilling a request in an ordinary workspace
- **THEN** the reply names exactly the checked workspace, including correct URI escaping, and no parent or private state location.

#### Scenario: Private or unavailable root

- **WHEN** the workspace falls within private application data or no longer has its captured identity
- **THEN** no workspace name is returned.

#### Scenario: Idle peer

- **WHEN** a server requests roots or sampling outside any associated exchange
- **THEN** the client refuses the request and sends no local data.

### Requirement: Identify the MCP catalog entry

Live and cached MCP tool specifications SHALL carry a checked alias and original name separately from the unique name. Provider inputs and permission selectors SHALL keep their existing identities. Unsafe identity text SHALL be withheld from projections.

#### Scenario: Two aliases list one original name

- **WHEN** two servers list tools with the same name and one later becomes unavailable
- **THEN** the listings retain their distinct identities and names, and stale status conveys no authority.

### Requirement: Coalesced MCP list notifications

Kuru SHALL observe configured MCP tool-list changes on active stdio and HTTP streams and between calls. It MUST keep bounded per-alias change state, independent of active call progress and receipts. A negotiated Streamable HTTP session offering change notifications SHALL own an independently cancellable listening stream.

#### Scenario: Notifications arrive without an active request

- **WHEN** an initialized stdio worker or a negotiated HTTP listener receives many list-change notifications
- **THEN** Kuru records one pending refresh for that alias without retaining notification bodies, renewing a call's progress, altering receipts or exposing a workspace
- **AND** a method carrying a request ID cannot act as a change notification

#### Scenario: A standing stream disconnects or is unavailable

- **WHEN** a legacy Streamable HTTP server rejects standalone GET with 405, disconnects immediately or sends a resumable event ID
- **THEN** Kuru avoids retry loops, keeps its listening cursor separate from request cursors, respects retry pacing and never replays the originating tool call
- **AND** a 401, 403 or 404 before the session has accepted a listening stream only ends listening and keeps the published routes, while the same answers to a later reconnect revoke them
- **AND** session expiry prevents further use of its routes, and shutdown cancels and joins the listener before any session DELETE

#### Scenario: A peer has no negotiated listening stream

- **WHEN** a configured alias is disabled, lacks an advertised list-change capability or negotiates a revision without the legacy HTTP listening contract
- **THEN** the client makes no standing GET for that alias

### Requirement: Read checked MCP content as untrusted text

Kuru SHALL authorize an exact configured alias and listed URI or prompt before fetching, bind the read to current authority and validate the response. Only a user path can retrieve a prompt. Both operations SHALL preserve bounded redacted text and alias attribution, never convert server text into instructions or tool grants, and preserve cancellation, transport cleanup and no automatic replay.

#### Scenario: Denied or unattended request

- **WHEN** a selected address or prompt is denied or requires an unavailable foreground choice
- **THEN** Kuru reports a structured refusal without sending a fetch, including before opening a new server for that operation

#### Scenario: Text and identity

- **WHEN** a listed resource or a prompt with its required arguments returns valid text
- **THEN** Kuru projects bounded text with the server alias and original identity, excluding recognized secrets, role changes and unrelated metadata

#### Scenario: Unsafe or interrupted result

- **WHEN** the URI differs, required arguments are absent, the body is unsupported or oversized, or a request is cancelled
- **THEN** no partial body enters the result, no second fetch starts and Kuru retains transport ownership through cleanup

### Requirement: Answer MCP questions on the originating tool call

For handshake revisions Kuru SHALL support bounded MCP elicitation on the originating tool call, in form mode from 2025-06-18 and URL mode from 2025-11-25. The client MUST validate answers, MUST NOT infer them from server defaults or model output, and SHALL cancel without waiting when no human is available. Sampling and unrelated or unsupported requests MUST remain refused.

#### Scenario: Answer the right server

- **WHEN** an active stdio or Streamable HTTP tool requests a valid form or link
- **THEN** the original request ID receives the person's accept, decline or cancel action, with typed content only for an accepted form, and no answer is sent on another call.

#### Scenario: No eligible respondent

- **WHEN** a headless or relay turn receives a supported request or the foreground respondent disappears
- **THEN** Kuru returns cancellation without opening a browser, consulting a model or waiting for anyone else.

#### Scenario: Preserve transport ownership

- **WHEN** human review takes longer than the normal inactivity interval
- **THEN** Kuru excludes human waiting from inactivity, keeps cancellation effective, limits repeated questions and resumes ordinary progress checks on reply.

#### Scenario: Invalid or unsupported question

- **WHEN** a server sends malformed fields, an unsafe URL, an elicitation outside a call or a request incompatible with the negotiated version
- **THEN** Kuru withholds private input and launches no external process.

### Requirement: Recognize and call stateless MCP servers

Kuru SHALL select the revision per admitted server without a configuration switch. A stateless client MUST carry its protocol version, identity and capabilities on every request, omit initialization, roots, sampling and session state and check the result type. Cancellation MUST close the HTTP response or signal the in-flight stdio request ID. A lost response MUST NOT replay a call or falsely settle an effect.

#### Scenario: A dual-era or modern peer answers discovery

- **WHEN** a server advertises support for 2026-07-28
- **THEN** the client uses per-request metadata, no handshake, no session and no unsolicited GET or DELETE, including on repeated listing and tool use.

#### Scenario: A handshake peer receives a probe

- **WHEN** stdio returns an unrecognized error, exits or falls silent, or an HTTP client error other than 401 or 403 lacks a recognized modern refusal
- **THEN** the client uses the existing handshake. It recognizes all four earlier revisions, keeps the choice for the active peer and can check it again when no longer valid. Silence follows the ordinary inactivity rule. After an exit, Kuru confirms cleanup and starts the same command only once more, without a probe.

#### Scenario: Incompatible versions

- **WHEN** discovery or a recognized unsupported-version refusal offers no compatible revision, including no handshake revision that Kuru supports
- **THEN** Kuru reports the incompatibility and safe offered versions on that alias, without treating a modern error as permission to initialize.

#### Scenario: A response ends before confirmation

- **WHEN** a stateless HTTP response breaks before the tool result, even after an SSE identifier
- **THEN** Kuru reports the outcome as unknown without resuming or resubmitting. A later explicit listing can start afresh.

#### Scenario: A caller stops work

- **WHEN** a stateless operation is cancelled
- **THEN** a waiting HTTP body is dropped or the owned stdio worker sends the matching cancellation notice and retains cleanup. An unconfirmed external effect remains uncertain.

### Requirement: Resume stateless MCP calls after private input

The client SHALL offer form and link elicitation on eligible foreground tool, prompt and resource requests. It MAY resume an input-required result only on the admitted operation after all requested inputs are confirmed. Each continuation MUST have a fresh ID and preserve original parameters and any current opaque state exactly. Answers and state MUST stay out of actor context, logs and history.

#### Scenario: Request another response

- **WHEN** a stateless tool returns a form followed by another question
- **THEN** each accepted answer goes to that alias over the same transport with the exact request and matching state. An omitted state is absent from that continuation, as are any earlier answers.

#### Scenario: Stop a question without retrying

- **WHEN** any question is dismissed or declined, input is unsupported or exceeds the call budget, or foreground ownership is missing or lost
- **THEN** no answer or repeated operation is sent and other work cannot inherit its state.
- **AND** the unfinished call is reported as unconfirmed input, not as an unknown outcome, and the server stays available.

#### Scenario: An answer has an uncertain result

- **WHEN** a response breaks after the client sends an accepted answer
- **THEN** Kuru does not resend it and preserves the unknown outcome.

### Requirement: Listen for stateless MCP list changes

Kuru SHALL use subscriptions/listen for advertised stateless list changes on stdio and Streamable HTTP. A signal MUST match the subscription ID and a requested, acknowledged filter. Subscription traffic MUST NOT grant authority, expose client context, renew a tool's progress or trigger replay. Shutdown SHALL cancel the subscription on its own transport.

#### Scenario: Acknowledgment and delivery

- **WHEN** a server accepts a subset of requested tool, prompt and resource list changes
- **THEN** only matching acknowledged notifications mark that alias for refresh, including during calls, and no individual resource subscription is requested

#### Scenario: Shared stdio

- **WHEN** notifications and an active operation share a stdio pipe
- **THEN** the worker keeps request identities distinct, services the active request and sends cancellation for the still-live subscription when the worker closes

#### Scenario: Independent HTTP stream

- **WHEN** the active alias uses stateless HTTP
- **THEN** the client listens with a dedicated POST and ends that response on shutdown or replacement
- **AND** a lost stream can reconnect with pacing and a fresh ID without a GET, a reused cursor or another tool dispatch

### Requirement: Send checked images on the subscription route

Kuru SHALL recognize PNG, JPEG, WebP and static GIF by content under independent encoded and decoded limits. It SHALL preserve proportions and disclose any resizing. Subscription user and checked tool-result images SHALL be native visual inputs. A known model incompatibility, count or payload excess, animation, invalid data and unsupported roles MUST fail locally without disclosing the bytes in errors.

#### Scenario: A bounded decoded image

- **WHEN** a valid input exceeds the output side limit within the file and decoded bounds
- **THEN** preparation reports the source and resulting dimensions, applies orientation and retains the resulting pixels in the typed image block

#### Scenario: Ordinary and continued input

- **WHEN** an image in an ordered user message or an associated successful function result reaches an eligible subscription request
- **THEN** the provider receives an image object at the correct position on that request, and subsequent continuations retain it without exposing it to another actor or as encoded text

#### Scenario: Sourced limits

- **WHEN** the selected model expressly excludes image input or the complete request exceeds its image count or payload ceiling
- **THEN** dispatch is refused with the distinct cause and no attempted inference, while unknown capabilities remain preserved and absence alone does not refuse a valid request

### Requirement: Open project images for an authorized actor

Kuru SHALL offer `image_read` to permitted parts with a compatible subscription route, enforcing both image and file-read rules against the same verified target. It SHALL keep nested instruction review independent, apply the attachment media limits, and expose bounded metadata on ordinary output surfaces. Only the caller's typed result may carry pixels.

#### Scenario: Deny and approval precedence

- **WHEN** either selector denies the path or requires approval
- **THEN** denial wins over approval and allow, approval wins over allow, and a caller without the required foreground approval receives a typed refusal

#### Scenario: Changed facts and nested instructions

- **WHEN** a requested image has acquired nested instructions or its target changes during review
- **THEN** actor access remains subject to the instruction gate and checked target, and a failed review or a changed target releases no image

#### Scenario: Direct tool refusal

- **WHEN** `kuru tool image_read` or `kuru tool lsp` needs a foreground grant or hits an explicit denial
- **THEN** it leaves stdout empty, exits with status 3 and reports the tool name, message and corresponding `permission_required` or `permission_denied` error in the final JSON line on stderr

#### Scenario: Bounded projection

- **WHEN** a bounded image needs scaling
- **THEN** its dimensions and reduction are reported and the normalized pixels are prepared once for the caller

#### Scenario: Invalid or excessive data

- **WHEN** the input is unrecognized, malformed, animated, over a file or decoded limit or would exceed the shared turn allowance
- **THEN** the call reports the matching failure without disclosing bytes or retaining a recovery handle to them

#### Scenario: Actor and receiving model

- **WHEN** a part lacks workspace authority or the actual provider request cannot support images
- **THEN** the part cannot obtain an image by proposing an unoffered call, and unsupported replay of image-bearing context fails before dispatch

### Requirement: Ask one question within an acting part's turn

Kuru SHALL expose `ask_user` as a native tool under the mode's ordinary eligibility, permissions, hooks, result projection, settlement, accounting and cancellation rules. Its only possible respondent SHALL be the local foreground person. A response MUST NOT grant permission or supply any other pending request.

#### Scenario: Permission and identity

- **WHEN** a part eligible for tools proposes a question
- **THEN** the default is allow and an ask rule requires only the question itself
- **AND** a matching deny hides and blocks it even under a competing allow or ask
- **AND** malformed input and rejected or invalid rewritten calls cannot reach a person

#### Scenario: Await a person

- **WHEN** a permitted question reaches its respondent
- **THEN** the call can wait without an elapsed-time cutoff and returns the accepted answer or explicit dismissal on the same call to the same actor
- **AND** only the question and intended identity are displayed, with no attached private history

#### Scenario: Nobody to ask

- **WHEN** a caller has no foreground human or its respondent is lost
- **THEN** the call settles as unavailable or cancelled without substituting a default, a model reply, a permission decision or an answer from another client

### Requirement: Owned shell jobs across turns

Kuru SHALL expose distinct `shell_start`, `shell_poll` and `shell_kill` operations under normal tool permissions, hooks, budgets and receipts. Each start MUST satisfy shell authority for the effective command and retain the owning session barrier and native process tree. A successful start SHALL return an opaque session handle without awaiting exit. Turn completion and elapsed time MUST NOT stop an admitted job started by a part.

#### Scenario: Start requested or rewritten

- **WHEN** a part proposes a background start, including one changed by a hook
- **THEN** the usual shell gate and any stricter operation rule apply before launch, an explicit denial wins and unattended callers cannot grant themselves authority
- **AND** the same checked workspace and effective process policy apply as for a foreground command

#### Scenario: Slow command and repeated poll

- **WHEN** a command outlives its turn and writes across several reads
- **THEN** each authorized reader can obtain status and further bounded redacted output, with omissions visible, no duplicated previously delivered bytes and no unresolved secret suffix
- **AND** completed status includes the exit outcome and replaying a settled turn performs no further launch

#### Scenario: Stop and session release

- **WHEN** the person or an authorized part stops a job, the owner is lost, the session changes or the host shuts down
- **THEN** the appropriate native owners cancel and reap their complete trees using retained authority
- **AND** stalled cleanup is reported and retains ownership, capacity and the session barrier until confirmed

#### Scenario: Exhausted admission or stale handle

- **WHEN** a start would exceed the bounded live and retained capacity or a later operation supplies a missing, evicted or different session's handle
- **THEN** Kuru refuses without starting or controlling a process or revealing output from another job

#### Scenario: Temporary worker owns a command

- **WHEN** a worker starts a command in an authorized session
- **THEN** the same admission limits and retained native ownership cover the command, and only that worker can exercise its handle
- **AND** the worker closes its owned commands when it finishes, fails or is cancelled, without affecting the part's jobs
- **AND** unresolved cleanup retains the native owner and session barrier until verified

### Requirement: Protect standing user configuration

Built-in file mutation tools SHALL refuse changes in the selected Kuru user configuration directory within the workspace, including resolved aliases and new files. Ordinary write grants and invocation approval MUST NOT override this restriction.

#### Scenario: Generated project settings
- **WHEN** a file tool requests creation or modification inside an overlapping user configuration directory
- **THEN** Kuru rejects the operation before mutation and retains ordinary file access outside the protected directory subject to existing policy.

### Requirement: Permission before hosted web search

Kuru SHALL offer `web_search` as a native function only on a search-capable ChatGPT subscription. The effective query MUST pass normal hooks, tool budgets and permission rules before leaving Kuru. The default SHALL be ask. A separate authorized request MUST require hosted web search and include only the query and fixed search instructions. No ordinary part request SHALL carry a hosted search tool.

#### Scenario: Search proposed or rewritten

- **WHEN** a part proposes a query or a pre-tool hook changes it
- **THEN** the effective query is subject to the search permission and explicit deny wins
- **AND** a missing approval produces a structured refusal without dispatch, including headless calls

#### Scenario: Route or credentials change

- **WHEN** an API-key or demo route is active, or the subscription destination differs from the one that received the tool
- **THEN** no hosted search is sent through the unavailable or substituted route
- **AND** `web_fetch` remains subject to its existing transport and address policies

#### Scenario: Results and evidence

- **WHEN** a separate subscription reply proves a completed search with usable source addresses
- **THEN** the actor receives bounded, redacted, explicitly untrusted evidence and its sources with omissions visible
- **AND** the search request and reply do not replace pending private actor continuation data

#### Scenario: Refusal or malformed evidence

- **WHEN** the request fails, the service refuses, or the reply lacks trustworthy search evidence
- **THEN** the tool returns a bounded Kuru-authored error without remote diagnostic text, credentials or an invented source

### Requirement: Responses tool strictness

Kuru SHALL select strictness per offered function from the Responses schema subset before measuring or dispatching the request. Eligible schemas SHALL be strict. Ineligible schemas SHALL stay non-strict. Kuru SHALL preserve MCP declarations, dispatch constraints, permission evaluation and local argument checks. Kuru SHALL NOT retry a rejected request by downgrading strictness.

#### Scenario: Mixed tool catalog

- **WHEN** a request contains a closed eligible tool and an MCP tool with unsupported schema keywords
- **THEN** repeated builds use identical tool bytes, mark only the eligible tool strict and preserve the MCP schema

#### Scenario: Omitted native argument

- **WHEN** the strict projection makes an optional native argument required and nullable
- **THEN** a null for that argument has the same meaning as omission at hook and permission review and during execution
- **AND** explicit required arguments and server-declared MCP values keep their semantics

### Requirement: Headless file permission outcomes

Direct file access requests using `file_read`, `file_write`, `file_edit` or `file_delete` SHALL return distinct permission outcomes for a required approval and an explicit denial. A personal package or hook MUST NOT change that decision.

#### Scenario: Required approval and explicit denial

- **WHEN** a caller invokes a file tool without a reviewer or against a deny rule
- **THEN** Kuru leaves stdout empty, exits with status 3 and returns the tool, message and corresponding `permission_required` or `permission_denied` error in the final JSON line on stderr
- **AND** no refused effect occurs

### Requirement: Explicit transcription under one approved ChatGPT session

Only the active ChatGPT session SHALL submit an explicitly supplied bounded recording to the fixed transcription service. The operation MUST verify the session selected for this clip before every send, including retries and MUST NOT send prompts, conversation, local paths or credentials for another route.

#### Scenario: A valid clip on the selected session
- **WHEN** the session accepts a clip and the service returns a usable transcript
- **THEN** the connector SHALL send one WAV file in the transcription request and return bounded plain text without storing the recording or contacting a conversation endpoint

#### Scenario: Missing sign-in or replaced destination
- **WHEN** the session is unavailable, the login has changed since selection or the recording is empty, silent or too large
- **THEN** the connector SHALL reject transcription without sending any audio

#### Scenario: Unavailable service or unusable response
- **WHEN** the service refuses a request, stalls, redirects or supplies an oversized or invalid response
- **THEN** the connector SHALL return an actionable fixed error after applicable bounded recovery without exposing provider data or moving the recording to another route

#### Scenario: Login replaced after refusal
- **WHEN** a temporary response permits retry and the selected sign-in has since changed
- **THEN** the connector SHALL fail without sending the recording again

#### Scenario: Slow upload
- **WHEN** the transport consumes successive pieces of a recording
- **THEN** the connector SHALL renew the wait for response headers on that progress
- **AND** it SHALL bound silence during upload and after the final piece

#### Scenario: Hosted draft with paragraph boundaries
- **WHEN** an otherwise valid transcript contains carriage returns, newlines or tabs
- **THEN** the connector SHALL convert those separators to spaces for editing and continue to reject unsafe control characters

### Requirement: Guest decisions use only reviewed rules and a one-time answer

The connector SHALL offer a guest permission service bound to the retained root and reviewed configuration. It MUST continue to honor configured rules and defaults, and MUST neither read nor create a remembered grant for a guest invocation.

#### Scenario: Existing grants on the same workspace

- **WHEN** the person has already approved a matching file for the session or across sessions
- **THEN** the ordinary service honors that grant
- **AND** the guest service on the same checked workspace still needs a fresh decision for an ask rule.

#### Scenario: A one-time grant

- **WHEN** an eligible responder allows the named pending invocation once
- **THEN** only that operation proceeds and the next matching invocation requires another decision
- **AND** a session or persistent answer on the guest path cannot authorize an invocation.

#### Scenario: Rules precede review

- **WHEN** the project allows or denies an invocation under an explicit rule or an effective default
- **THEN** that result also holds for the guest without prompting or inspecting the person's grants.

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

### Requirement: Fit the prepared Chat Completions request

The connector SHALL build and measure the same bounded Chat Completions payload for actor work and compaction. It SHALL preserve instruction, history, model, effort and tool boundaries, and keep the caller's answer constraint separate from tool strictness. The request MUST reject unsupported images and incompatible typed blocks before dispatch.

#### Scenario: Compose a request for a local model
- **WHEN** an actor works with a selected model, available tools and a labelled context assumption
- **THEN** request sizing includes framing, instructions, role-labelled messages, any paired continuation, schema, functions and configured effort
- **AND** a strict function definition is sent only with explicit server support and an eligible schema

#### Scenario: Read previous history
- **WHEN** historical assistant records and tool results come from an earlier turn or another protocol
- **THEN** assistant messages keep their role and prior results are explicitly labelled historical tool data
- **AND** tool data cannot become instructions, a user directive or proof of a pending call

### Requirement: Settle Chat Completions streams

A Chat Completions connector SHALL project one bounded stream into Kuru's normalized observations. Only an unambiguous successful terminal response with complete calls MAY authorize a durable answer or tool dispatch. Status failures MUST use the existing private diagnostic and retry policy. Silence, cancellation and bounded resource use govern progress.

#### Scenario: Observe a complete stream
- **WHEN** a service fragments text and indexed function arguments across events and reports optional usage at completion
- **THEN** text and call fragments preserve order, final calls use distinct identifiers with valid JSON arguments and reported counts retain absent versus zero values
- **AND** each complete call still requires Kuru's permission, argument and dispatch checks

#### Scenario: Reject incomplete or unsafe responses
- **WHEN** a response truncates, contradicts a prior fragment, repeats an ID, exceeds a limit or fails to finish
- **THEN** Kuru commits no partial answer or call and reports a bounded diagnostic without server-supplied error text

#### Scenario: Bound HTTP attempts
- **WHEN** a connection rejects a request, stalls or returns a transient status
- **THEN** retryable failures use one operation budget and authenticated endpoint, with each actual attempt recorded
- **AND** a progressing stream can cross multiple silence windows while a stalled stream terminates without replay

### Requirement: Keep Chat Completions reasoning within a live tool exchange

Raw reasoning returned beside a Chat Completions answer MUST remain connector-private to the producing actor's live tool exchange at the same recipient and model. It MUST NOT enter messages, logs, summaries, events, persistent history or exchanges with other actors or providers.

#### Scenario: Continue a tool exchange
- **WHEN** a service requires the reasoning associated with a completed tool request
- **THEN** the next matching request returns that service's thinking under the original field, followed by the validated tool results in call order
- **AND** absent, duplicate or unrelated results cannot unlock a private continuation

#### Scenario: Change recipient or lose pending state
- **WHEN** the owner, session, turn, model or credential changes, or required live material is gone
- **THEN** the earlier reasoning cannot be sent or reconstructed from stored data
- **AND** a server that requires unavailable reasoning can reject the exchange without an automatic retry through another route

### Requirement: Independently authorized Messages routes

Kuru SHALL support the Anthropic Messages protocol behind the provider boundary. The built-in `anthropic` route SHALL use its own service endpoint and `ANTHROPIC_API_KEY` by default. A named Messages section MUST supply its own endpoint and key variable. No route may reuse another route's key or login implicitly.

#### Scenario: Configure two services

- **WHEN** the built-in route and a named Messages section both have complete settings
- **THEN** each selection sends only its own environment key in the service key header and a fixed version header to its reviewed destination
- **AND** changing the protocol of the built-in route fails with the section named

#### Scenario: Repository requests a destination

- **WHEN** a repository selects a Messages route or changes its credential source or destination
- **THEN** discovery and inference wait for the applicable workspace review
- **AND** offline diagnosis reports key availability without displaying a secret, contacting a provider or granting the key to a tool

### Requirement: Stream Messages through the existing actor contract

Kuru SHALL translate selected tools and ordered content into bounded Messages requests. It MUST mark the shared instruction prefix when present and the growing input for caching on every request. Strict inputs MUST be limited to schemas accepted by this adapter. Responses SHALL use the existing event, attempt and cancellation contracts.

#### Scenario: Two tools finish in one round

- **WHEN** streamed content carries a summary, signed reasoning and two calls with fragmented inputs
- **THEN** only the producing part receives the private summary and both results return together in the next request
- **AND** signed state is confined to the matching continuation in memory and absent from logs, persisted data, public output and other actors' requests

#### Scenario: The next round gains instructions

- **WHEN** workspace instructions change during a tool round
- **THEN** the new instructions apply and any incompatible private continuation is discarded
- **AND** the tool calls and results remain valid on the same provider

#### Scenario: An operation cannot continue

- **WHEN** a request encounters rejection, refusal, truncation, cancellation or an incomplete stream
- **THEN** Kuru reports a bounded local outcome without exposing a remote body
- **AND** only an eligible explicit rejection before acceptance can retry within the existing budget

### Requirement: Recognize a project API recipient

A conversation SHALL check the selected API recipient before provider contact. Recognition MUST bind the canonical project and physical store to the protocol and full normalized endpoint. Kuru MUST require affirmative local review before disclosing existing project context to an unknown recipient. Retain only opaque evidence outside history. Only a verified unused project MAY establish one initial direct destination without prior approval.

#### Scenario: Reuse an existing approval
- **WHEN** a person confirms an endpoint in an existing project and later chooses another alias, credential or model at that exact destination
- **THEN** the approved destination is recognized on resume and in new sessions without another review.

#### Scenario: Separate configuration authority
- **WHEN** a trusted configuration or a command selects another endpoint, a different path or a different protocol at the same address
- **THEN** the person sees the provider name, protocol, origin and destination fingerprint without the private path, query or credentials
- **AND** declining, missing terminal input or lack of a decision cannot grant permission or trigger a catalog request for the conversation.

#### Scenario: Inspect without disclosing context
- **WHEN** a person lists models outside a conversation or inspects credentials
- **THEN** those operations remain independent of project disclosure and grant no approval.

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

### Requirement: Constrain advertised structured answers

Messages and Chat Completions SHALL send a native answer format only for a request carrying a caller's schema when the selected route advertises structured outputs for that model and the original schema fits its documented subset. The final answer MUST still pass local validation.

#### Scenario: Use an eligible native constraint

- **WHEN** a matching catalog advertisement and a compatible answer schema are present
- **THEN** Messages uses `output_config.format` and Chat Completions uses `response_format.json_schema`, preserving the original schema, effort and tool settings
- **AND** offline sizing and dispatch use the same body without a second schema instruction

#### Scenario: Keep advertised capabilities separate

- **WHEN** discovery is absent, a different model advertises the capability, only strict tools are supported or the schema is incompatible
- **THEN** Kuru supplies a schema instruction without selecting a native answer format
- **AND** a different route, a matching model name and a configured assumption cannot supply the missing advertisement

#### Scenario: Avoid disclosure and downgrade

- **WHEN** a request has no caller answer schema
- **THEN** the adapters send no answer constraint or caller schema instruction
- **AND** an explicit invalid-schema refusal never authorizes a downgrade retry
