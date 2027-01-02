# Providers, tools and protocols

Kuru normalizes provider output into ordered content blocks, including text and
tool-call proposals. Typed tool results retain their call IDs and JSON values;
the native connector sends matching results in the pending request's call
order. The runtime owns permission checks, peer routing, memory and tool
execution. Providers do not own the actor pool.

Native continuation state, including encrypted reasoning, stays private to the
actor and is not reconstructed from stored conversation text. Legacy string
receipts are interpreted only at the existing live pending-call boundary with
matching IDs. A current legacy receipt preserves a boolean `is_error` flag;
omitting it retains the legacy success default, while a nonboolean flag refuses
the receipt before inference. An old message that happens to contain JSON remains text, and an
unsupported content block fails before provider dispatch rather than being
silently discarded. The CLI returns a settled text answer; the TUI can display a
provisional preview of the selected speaker's stream.

`CompletionRequest.current_message_count` identifies the retained suffix from
the current actor invocation. The live tool handshake matches only that suffix,
preserving earlier receipts as history even when a bounded projection omits an
assistant record. Current peer messages may appear between receipts and remain
in the native request. Direct callers that omit the boundary get a fresh request;
the connector does not infer a native continuation from historical content.
A continuation belongs to the request's `actor` key. Consultations and
compactions use separate keys, so neither one disturbs a part that is still
waiting for its own tool results.

## Per-part providers

Kuru resolves [a part's assignment](configuration.md#assign-a-provider-to-a-part)
before constructing its request. Actors share a connection and model catalog
per configured provider and keep independent histories. Each additional recipient must
already have project approval or receive it from the local terminal before
discovery or inference. Remote submissions and unattended dreams cannot
grant access.

The effective connection supplies context limits, tools and prices. It
also handles the receipt following a tool call, delegated worker requests
and any offered subscription search. Each invocation in the ledger records
the provider and model that served it. A failed assignment is reported for
that part and cannot silently select the session default.

## Saved reasoning

The subscription and API-key Responses routes request
[`reasoning.encrypted_content`](https://developers.openai.com/api/docs/guides/reasoning)
with `store: false`. Only reconciled terminal output from a successful
turn-bound deliberation, consultation or speaking call is eligible. Kuru
retains encrypted items in provider order, including the ID when supplied.
Visible assistant text, tool arguments, receipts and readable summaries keep
their existing storage locations. Private item positions link those records
without copying their bodies. Kuru never decrypts the reasoning.

A later request can include the group only with that actor's own admitted
history in the same session, on the same model, endpoint and login or API key.
A bearer refresh under the same subscription login preserves the binding.
The connector checks the original assistant, the ordered summary links and
every matching typed tool receipt. A missing receipt, changed companion,
hidden history or advanced compaction cursor leaves the group out. Replayed
calls are input history and never authorize another tool execution.

Whole groups compete for space after the current input and any live tool
handshake. The final estimate counts the actual wire bytes, including
resupplied items. The context report counts omitted groups. The normal text,
media and context limits still apply. On an explicit
`invalid_encrypted_content` rejection before output, Kuru reports the refusal
and retries that request once without saved groups. The current tool results
stay in place. A partial stream or uncertain transport failure cannot trigger
this recovery. Each send uses the same request budget and usage ledger.

Resuming or safely retrying a pre-dispatch interruption uses the same
selection. A completed turn returns its stored answer without provider work.
A possibly dispatched turn still refuses retry. See
[project memory](memory.md#native-reasoning) for retention and exclusions.

## Subscription image input

Use [Alt+I or `run --image PATH`](usage.md#attach-an-image) to attach
project files. Each file passes `file_read` before decoding. A failed
headless selection ends with a JSON diagnostic on stderr. The `error`
field distinguishes `permission_required`, `permission_denied` and
`image_rejected`. No turn or inference request follows the rejection.

F2 inside the terminal attachment panel requests a local clipboard image.
It never follows a file URL or interprets text as an image. Encoded
selections have the same 20 MiB cap as files. For native desktop bitmaps
(macOS TIFF and Windows DIB), Kuru accepts a transfer up to 128 MiB and
applies the same pixel limits and PNG conversion. These desktop formats
are unavailable as file uploads.

The `codex` connector accepts [image inputs](https://developers.openai.com/api/docs/guides/images-vision?api-mode=responses)
in a typed user message and in a matching, successful native
[function output](https://developers.openai.com/api/docs/guides/function-calling).
Each image occupies an `input_image` block with a PNG data URL. A text
mention or JSON field never loads an image. Demo and API-key requests
refuse image blocks before inference. A model explicitly excluding images
also refuses them. A missing modality list leaves support unknown.

The caller's selected subscription model determines whether its tool
list includes `image_read`. An unavailable tool cannot be invoked by
guessing its name. The request takes a project-relative `path` under
both file and image read permissions. Kuru pairs a successful call ID
with size metadata and an `input_image` for that part. The image stays
in the part's private history, including typed exports. Other parts,
post-tool hooks, cards and public events receive no pixels from that
call. A part can still describe what it saw. If the picture does not fit
beside those already in the part's request, the call returns an error and
the turn goes on. Each continuation checks the current model and request
limits again.

Kuru detects PNG, JPEG, WebP and GIF by file content. It rejects animation,
unreadable data, files over 20 MiB and dimensions over 65,535 pixels per
side. The decoded buffer and the equivalent RGBA canvas must each fit
128 MiB. Preparation applies orientation, fits the image proportionally
within 2048 by 2048 pixels and returns the source and final sizes. The
prepared PNG contains 8-bit RGB or RGBA pixels without file metadata.
Redaction does not scan pixels.

An ordered attachment set can carry up to 14 MiB of Base64 image data,
1,500 images and 128 MiB of decoded RGBA pixels. The same limits apply
separately across all image tool results in one turn. Kuru keeps the
2 MiB text and framing limit and separately bounds selected image URLs to
32 MiB and total decoded RGBA work to 128 MiB per request. The provider
limit is 1,500 images and 512 MB of total request data, subject to lower
advertised `max_input_images` or `max_payload_bytes` values. These checks
are independent of the model's context window. When history holds more
pictures than one request can carry, Kuru leaves out whole older messages
with pictures and keeps the other history. Pictures that the part never
received itself go first. The omission notice counts these rows.

Kuru estimates one visual token per 32 by 32 pixel patch, rounding up
each axis. Only the data URLs are excluded from text sizing. The final
byte count includes them. This local estimate can differ from a model's
own resizing, tiling and billing rules. Native continuation preserves
each image for the actor that received it. Diagnostics carry counts and
sizes without image contents.

The local driver binds prepared images to the user entry in order. Before
recording a new turn it checks the mandatory images against the selected
part's model, or the common model when all candidate parts agree. Each
actual request still checks the selected context, including any per-part
model limits. A pre-turn rewrite changes the question and preserves its
attachments. A part that both drafts and answers receives the same image
set once per request.

An exact retry matches the text, target and ordered prepared images. A
safe interrupted retry recovers its images from the original session
entry without reading the source files again. Compaction can summarize
context while the stored conversation and its forked prefix retain the
original image blocks. Treat typed session exports as sensitive because
they include those blocks. Forgetting a note leaves conversation images
intact. Purging the project store removes them with its conversations.

## OpenAI authentication and models

The default `codex` provider uses Kuru-owned ChatGPT authentication and direct
HTTPS requests to the subscription service. It does not launch Codex CLI or
app-server. `kuru login` starts browser OAuth with PKCE and a checked local
callback; `kuru login --no-browser` leaves opening the URL to you, and
`kuru login --device` uses device authorization. `kuru auth` prints redacted
local status as JSON. `kuru logout` requests revocation and signs out locally.

The local listener waits up to ten minutes for a matching browser authorization.
Five seconds of silence ends one callback read or write. Device polling starts
only before the issuer's expiry, using ten minutes when no expiry was supplied.
An admitted exchange can finish after either authorization wait. Native auth
allows ten seconds to establish a connection and sixty seconds without response
headers or further body data, with a separate response byte limit. Refresh
permission limits starting each POST. The owner settles a sent rotation even
after that permission expires or its caller leaves.

The private `auth/openai` directory beneath Kuru's data directory contains
the authentication lease and one credential slot. A native marker binds the
physical directory to an opaque account under `io.kuru.chatgpt`. On macOS and
Linux it identifies the directory by inode number alone, because a restart can
change the device number. On Windows it uses the volume serial number and file
ID. A private file holds the sign-in on hosts without a credential facility. The first
ordinary use on a capable host verifies the old file's complete native copy
before atomically replacing the slot. The original file remains authoritative
until then. A fresh sign-in uses an empty revision for that step. Inspection
never moves a file or completes an interrupted native publication.

Native token bytes are split into generation-checked parts. The same lease
orders migration, rotation and sign-out. Kuru confirms the active generation
and checks session revisions before publication. A late login or refresh
cannot overwrite logout or a newer sign-in. An uncertain refresh requires
sign-in again to avoid replaying a possibly consumed token. A locked, denied
or unavailable native service prevents access and never selects file storage.
No other application's credentials participate.

The subscription route is a fixed compatibility dependency: client
`app_EMoamEEZ73f0CkXaXp7hrann`, issuer `https://auth.openai.com`, backend
`https://chatgpt.com/backend-api/codex`, and catalog `client_version=0.154.0`.
Its browser/token and device paths are fixed connector literals. Kuru's
loopback auth fixtures and subscription fixtures independently assert those
wire values; update the literal and the applicable fixture together. This is
not a public OpenAI support promise for Kuru, and it cannot detect an upstream
service change.

Logout waits for any active refresh to settle under the private credential
lease. It posts the latest stored refresh token once to
`https://auth.openai.com/oauth/revoke` with `token_type_hint=refresh_token`
and the fixed client ID. This endpoint shares the same compatibility dependency.
Kuru follows no redirects and makes no retry. With no grant it sends nothing.
It writes a signed-out revision even if the issuer refuses, the network fails
or you interrupt the wait with Ctrl-C. A local write failure that Kuru cannot
reconcile fails the command.

The remote result is separate. An acknowledgement can include a token the
issuer did not recognize and gives no guarantee that issued access tokens
stop working immediately. After an uncertain refresh the last saved token
may already have rotated, so the result stays unknown. Refusal and unknown
outcomes leave revocation unconfirmed. A second logout cannot retry a grant
already removed. Kuru leaves environment keys, MCP credentials and other
applications' stores alone.

Subscription requests use the fixed ChatGPT backend with bearer and account
headers. Kuru reads its model catalog, preserving advertised model IDs and
reasoning efforts. Responses stream over SSE with `store` disabled; a truncated
stream or missing successful completion is an error. Kuru supplies the messages
and tool schemas and keeps all tool execution, peer behavior and memory in its
own runtime. Subscription service compatibility and account access are separate
from the public API-key interface; deterministic protocol fixtures do not prove
live account access.

After browser or device sign-in succeeds, Kuru lists the current subscription
model IDs. If listing is unavailable, sign-in remains successful and Kuru shows
`kuru --provider codex models` retry guidance. Listing sends no inference request. Kuru also
fetches the selected provider's live catalog on every ordinary startup and each
`kuru models` invocation, so newly advertised models appear without updating
Kuru. It does not keep a daily disk cache or filter discovery through its pinned
metadata.

Select exact IDs such as `gpt-6-astra`, `gpt-6.1-sol`, `gpt-5.6-terra`, and
`gpt-6-luna` when your account advertises them. Kuru has no family shorthand
aliases named `astra`, `sol`, `terra`, or `luna`; explicit IDs remain unchanged.
The pinned catalog includes verified API context, output and pricing facts for
[GPT-6.1 Sol](https://developers.openai.com/api/docs/models/gpt-6.1-sol) and
[GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna). Matching
subscription slugs receive labelled API-equivalent prices, while subscription
limits come from their own advertisements. Undocumented tokenizer mappings stay
absent and use the labelled fallback estimate. New IDs can be discovered and
selected even when no pinned prices or tokenizer facts exist.

Compatible API catalogs may supply `context_window`, `max_output_tokens`,
boolean `capabilities` entries such as `tools`, a list of `efforts` and
a `prices` object. The rate fields and decimal units match
[model assumptions](configuration.md#model-assumptions). Each valid advertised
fact takes priority over the checked catalog and then configuration. Kuru
discards a malformed price schedule as a unit, including one that claims a
catalog citation or basis. A listing with duplicate IDs is ambiguous and
fails. A declaration never inserts a model into the provider's listing.
`kuru models` reports the source of enriched facts. A configured effort list
guides the picker and leaves unlisted explicit efforts up to the server.

Each `ResponsesProvider` owns one `reqwest::Client`, so its requests can reuse
that client's keep-alive pool while the provider instance remains alive. A
counted loopback fixture proves reuse for two completed HTTP/1.1 SSE requests
from distinct actors: one accepted socket for the reused provider versus two
when each request uses a fresh provider. This socket count is not a latency
measurement or a guarantee for incomplete, cancelled, or otherwise non-reusable
responses; provider instances do not share a pool.

The `responses` provider uses the [OpenAI Responses API](https://platform.openai.com/docs/api-reference/responses)
and the configured API-key environment variable. It discovers model IDs from
`/models`, submits messages and function tool schemas to `/responses`, and
passes configured reasoning effort and requests SSE streaming. API model catalogs do not necessarily
advertise effort capabilities; an empty effort list means no catalog restriction
was supplied, not that every effort is guaranteed to work. Provider failures use
fixed status and supported-code categories; Kuru does not retain or render remote
error messages, unknown codes, parser excerpts, or endpoint queries.

Providers implement `Provider::stream`; `complete` collects the same stream.
Normalized observations include text and refusals, explicitly visible reasoning
summaries, tool-argument fragments, usage and terminal outcomes. Cached-input
and reasoning-output token counts retain the distinction between missing and
explicitly zero values. These counts are components of the reported totals,
not additional tokens.

Only a validated completed response authorizes a tool call or a durable
assistant message. Native item IDs reconcile fragments and completed items with
the native terminal response before it is converted into content blocks; an
item ID is not a tool call ID, and a stream's output index never identifies a
terminal item. A non-empty terminal output is authoritative for ordering and
presence: reasoning or tool-call items it reorders, replaces or omits are a
legitimate completion, while text already shown to the user must still be
present under its item ID and still agree. A terminal envelope that restates no
output leaves the completed items it already delivered authoritative; an empty
one with nothing streamed is an empty completion. A complete terminal response
needs no preceding deltas. A failure or interrupted stream never authorizes a
partial tool call.

A tool call's name and call ID are whatever the stream announced for that item
ID; argument events carry arguments alone, and a backend may state the identity
once rather than repeating it on every event. Announcements that contradict
each other or the terminal response are an error, never a merge. Every tool
call reaching the runtime carries a name, a call ID and complete arguments: one
whose name or call ID was never announced, or whose arguments never settled as
valid JSON, fails the turn instead of dispatching.

Kuru sets no total time limit on a progressing model stream, catalog read,
subscription canary or inbound A2A turn. Each Responses send waits up to
600 seconds for headers. Catalog sends allow 60 seconds for headers and
60 seconds between nonempty body chunks. Both routes keep size limits.

The Responses reader fails after 300 seconds without a wire chunk. The runtime
also fails a turn or context compaction model call after 300 seconds without a
provider event, excluding time it spends handling the event, such as recording
usage. Before stream acceptance, response headers and nonempty diagnostic
fragments show progress. An explicit scheduled retry moves the start of
the next silence window to its wake time. During streaming, each forwarded
event restarts the window. Kuru follows the default SSE idle
timeout documented for OpenAI's own Responses client. The streaming protocol
provides no guarantee about the interval between events.

The existing call, token and cost budgets still apply. SSE keeps at most 2 MiB
of its retained response. Deltas and framing also have finite wire and parser
limits. A truncated, oversized, or failed stream is an error and is never
replayed after partial output. A successful terminal settles the request
without waiting for EOF. Conflicting terminal frames already buffered are
rejected.

The live preview is separate from semantic events, the turn journal and saved
conversation. Only the selected speaking request exposes text and visible
summaries, including when a relationship is the speaker. Private deliberation,
consultations, dreams, tool fragments and raw or encrypted reasoning do not
appear there. The visible preview clears with the turn. A successful
completion may separately retain the provider's settled summary for the
producing actor.

For ordinary retries Kuru resends an unchanged request only after an
explicit HTTP 429, 500 or 503 rejection, or HTTP 529 on
[Anthropic Messages](#anthropic-messages). The separate
[saved reasoning recovery](#saved-reasoning) can change the request once
when the provider refuses those items before output. Both use the
same per-credential budget, with at most three provider sends and
two delays. One credential makes at most four application HTTP sends in total,
including at most one subscription credential rotation. Fallback delays use
equal jitter in the ranges 250–500 milliseconds and then 500–1000 milliseconds. One
`Retry-After` delta-seconds or canonical IMF-fixdate value can raise that
delay. Kuru honors the minimum and remains cancellable. If the clock cannot
represent the retry and following silence window, Kuru stops. API quota and
billing responses remain terminal.

An explicit [API key pool](configuration.md#ordered-api-keys) permits a move
to the next configured credential on the same endpoint after those retries
are exhausted. The last rejection must still qualify. Its `Retry-After`
minimum applies to the move. The full request has a nine-send ceiling
including retries across keys. Smaller worker budgets still apply.
A part keeps a replacement during that turn and starts the next one with
the primary key. Catalog requests use the same order independently. Tool
results can retry only with the issuing key. The adapter prepares optional
native reasoning again for each exact recipient.

An actor can follow a [configured chain](configuration.md#choose-a-fallback-provider)
only when its first selection matches. One ceiling of nine inference sends
covers the entire request across providers, credentials, ordinary retries,
authorization replays and historical recovery. Catalog lookup is a separate
operation and cannot authorize a move. The actor starts a new provider
invocation only after settling an explicit eligible rejection on the prior
entry and checking the replacement's permissions. The runtime rebuilds the
request from the actor's own context using the new model's limits and prices.
A replacement cannot inherit another provider's native continuation,
personal or parent memory grants, or a pending tool result. Named providers
keep separate native reasoning even when they use the same endpoint and key.

A 429 with a quota code counts as a rate limit for the subscription.
On an OpenAI API-key connection an exhausted quota or billing rejection
is terminal. A second subscription 401 after rotation is also terminal.
Never combine Codex and an OpenAI API destination in a chain, even under
different aliases. A reviewed reference to that destination blocks the
chain before the first entry starts.

For provider failures, Kuru reads at most 8 KiB of a failed HTTP body and
stops after two seconds without new bytes. Known API
statuses and supported provider codes can produce a fixed diagnostic such as a
model-access, quota, rate-limit, or service failure; unknown response details
fall back to a fixed status or stream failure. After a response or stream is
accepted, malformed, partial, idle, canceled, disconnected, and decoding
outcomes are terminal and are never replayed. Ambiguous transport failures are
also never replayed.

Credential refresh remains under Kuru's private credential lease. A refresh
POST may repeat once only when the pinned native HTTP/1 transport reports its
audited connection-acquisition failure before the token request was dispatched;
a timeout can be part of that audited class, but timeout status alone does not
establish it. Proxy CONNECT, response, or other send failure also does not.
Possibly dispatched refreshes are reconciled against the exact durable
credential generation or pending record rather than replayed. Kuru does not
claim that the remote provider implements request idempotency.

`api_base` and `api_key_env` apply to the built-in `responses` provider or to
their own [named connection](configuration.md#named-providers). ChatGPT
credentials never go to the configurable API endpoint, and authentication
failures never select a different provider automatically. See
[authentication configuration](configuration.md#authentication) for command and
storage details. Live login and inference checks must be recorded separately
from local fixtures, including checks of the former subprocess adapter.

The `demo` provider is deterministic and requires no network or credentials.
It is useful for installation, rendering and pool tests. A successful demo
conversation is not evidence of live OpenAI authentication or inference.

## Anthropic Messages

Select `anthropic` or a [named Messages connection](configuration.md#named-providers).
Kuru uses the configured API prefix for `GET /models` and streaming
`POST /messages`. Requests carry `x-api-key` and `anthropic-version: 2026-10-21`.
See [API versioning](https://platform.claude.com/docs/en/api/versioning)
and [model discovery](https://platform.claude.com/docs/en/api/models/list).
Model selection requires a supplied or saved ID. The connector estimates
request size locally and reserves the configured output allowance. It
keeps unrecognized models and advertised effort levels.

Kuru sends text, tools, and typed tool results. It requests strict input
only for supported simple object schemas on models advertising support.
For `--output-schema`, a model that advertises `structured_outputs` can
receive a [native answer format](https://platform.claude.com/docs/en/build-with-claude/structured-outputs)
in `output_config.format`, alongside any selected effort. Kuru uses it for
flat objects with `additionalProperties: false` and string, number, integer
or boolean fields. It allows titles, descriptions and a list of required
fields. Other schemas and models receive a JSON instruction. Kuru checks
the answer locally in either case.

When a model advertises adaptive thinking, Kuru requests a summary. The
summary belongs to that part. Opaque signatures and redacted blocks stay
in the actor's pending exchange, outside transcripts, memory and diagnostics.
Results for one call batch travel together in call order. Changed instructions,
tools, effort or answer constraints drop the previous thinking blocks.
A mismatched session, operation, model or key cannot reuse the exchange.

Kuru marks the shared system prefix and growing conversation for
[prompt caching](https://platform.claude.com/docs/en/docs/build-with-claude/prompt-caching).
Input totals add uncached input, cache reads and cache creation. The
latter two remain visible as subsets. Missing usage stays unknown.
No OpenAI model prices or tokenizer assumptions apply to this route.

Before streaming, a rate limit, service rejection or overload (HTTP 529)
can consume a same-key retry unless the service forbids it. An explicit
[key pool](configuration.md#ordered-api-keys) or
[fallback chain](configuration.md#choose-a-fallback-provider) shares the
nine-send limit. A receipt stays on the key and model that requested
the tool.

A [processing timeout](https://platform.claude.com/docs/en/api/errors)
can arrive as `timeout_error` even with HTTP 500. Only an explicit
`api_error` can make HTTP 500 eligible for retry. A timeout or an
unrecognized HTTP 500 leaves the attempt unconfirmed and stops replay.
Spending limits, authentication failures, refusals, truncated output
and broken streams also stop the request.
A tool call becomes actionable only after the entire reply completes.

## Chat Completions

To use a local or third-party text model, add a
[named provider](configuration.md#named-providers) with
`protocol = "chat-completions"` and set `api_base` to its API prefix.
Choose an explicit ID with `kuru --provider local --model MODEL_ID`.
Omit `api_key_env` for a keyless service. If present, that variable alone
supplies a bearer token. Kuru does not forward a subscription login, use an
unselected connection's key or follow redirects. Changing a workspace
connection requires a fresh review. Endpoints for different protocols have
separate approvals for disclosure of private context.

The connector sends `GET /models` beneath that prefix. Servers without this
operation may return HTTP 404, 405 or 501. This yields an empty listing and
still permits an explicit model. A listing can supply `data[].id`,
`context_window`, `max_output_tokens`, `efforts`, boolean `capabilities` and
[`prices`](configuration.md#model-assumptions). A familiar model name
doesn't apply a different service's price, context window or tokenizer.
A positive `capabilities.strict_tools` enables the strict function shape for
eligible schemas only. Missing facts remain unknown unless an exact fact
or [configured assumption](configuration.md#model-assumptions) supplies them.

Requests use [Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)
at `POST /chat/completions`. Kuru sizes the serialized instructions,
messages, function schemas and any live tool continuation with its conservative
byte estimate. It sends the reserved answer allowance as `max_tokens`, a
selected effort as `reasoning_effort` and requests streamed usage. The model
must support the fields used and, for a tool round, automatic function selection.
Use a model declaration with `tools = false` for a text-only model.
This route does not accept images or explicit cache boundaries.

For `--output-schema`, Kuru sets `response_format.json_schema` only when
that exact model advertises `capabilities.structured_outputs = true` and
the schema fits the [strict JSON subset](https://developers.openai.com/api/docs/guides/structured-outputs).
Without both conditions Kuru sends a JSON instruction. The separate
`strict_tools` flag affects only functions. Kuru validates answers locally
and never retries an invalid-schema refusal with a weaker request.

The server must stream one choice with index zero in server-sent events.
The connector joins argument fragments by tool index. A matching finish
reason (`stop` or `tool_calls`) and `[DONE]` are both required. It accepts a
usage-only chunk after the finish or counts on the finishing chunk.
Missing token counts stay unknown. Malformed calls, duplicate IDs and
truncation fail before tool execution. The 2 MiB request and retained
response limits apply separately. A 64 MiB wire cap bounds stream framing.
The connection observes startup and idle bounds without a total deadline
for an advancing stream. A terminal error cannot reroute the request.

Only typed current results can answer pending call IDs. Kuru sends the
original assistant calls followed by matched `tool` messages in call order.
Historical tool results appear as labelled data in assistant history. Raw
`reasoning` or `reasoning_content` remains in the connector for the issuing
part's active tool exchange on the same model, credential and connection.
Kuru discards it after the exchange, never emits a summary from it and
does not reconstruct it from the transcript. A server that requires thinking
from a previous turn or session can reject that history.

### Compatibility evidence

Native loopback fixtures exercise the following differences. They do not
establish compatibility with every server release, model or chat template.

| Service | Covered by a fixture |
| --- | --- |
| [Ollama](https://docs.ollama.com/api/openai-compatibility) | No bearer header, a separate finish chunk and private `reasoning` |
| [vLLM](https://docs.vllm.ai/en/stable/features/tool_calling/) | Indexed parallel calls, argument fragments and a final usage-only chunk. Configure a parser that supports your model and automatic tool choice. |
| [DeepSeek](https://api-docs.deepseek.com/guides/thinking_mode) | Private `reasoning_content` replay within a tool exchange and token counts on the final choice. Thinking mode can require reasoning from earlier assistant turns when tools are available. |

A separate live test on macOS arm64 passed with Ollama 0.35.1 and
`qwen3:4b-instruct-2507-q4_K_M` (model digest `0edcdef34593`). Kuru streamed
a turn over loopback, used `file_read` to read a fresh token from `proof.txt`
in an isolated project and returned the token in the reply. This checks one
local configuration. Hosted services remain unverified.

To run the opt-in test, set `KURU_TEST_CHAT_URL` to a numeric loopback HTTP
base such as `http://127.0.0.1:11434/v1` and `KURU_TEST_CHAT_MODEL` to a
locally installed tool-capable model.

```sh
mise run //packages/kuru-memory:prefetch
KURU_TEST_SUPERVISOR_PREPARED=1 mise exec -- cargo test --locked -p kuru --test trust --all-features -- real_loopback_chat_uses_file_read_for_a_fresh_proof --ignored
```

## Function arguments on Responses

Kuru asks OpenAI Responses to enforce a function's argument schema when
it fits the [supported schema subset](https://developers.openai.com/api/docs/guides/structured-outputs).
It checks each tool before sending the request. Closed objects must require
every property. For a built-in tool such as `file_read`, an optional
`limit` can be sent as a required field that accepts `null`. Kuru treats
that `null` as omission before hooks, permission checks and execution.

Kuru sends an MCP server's schema unchanged. If it leaves a property
optional or uses an unsupported constraint, the request sets `strict`
to `false` for that tool. A server's explicit `null` stays intact.
Provider rejection is reported without silently relaxing a constraint.
Local permission checks and validation still apply to every call.

## Built-in tools

| Tool | Inputs | Authority |
| --- | --- | --- |
| `file_read` | `path`, optional `offset`, `limit` | Workspace read |
| `lsp` | `operation`, `path`, optional `line`, `column` | Trusted language server, language query and file read |
| `file_list` | `path` | Workspace listing |
| `grep` | `pattern`, optional `path`, `include_hidden`, `include_ignored` | Checked project search |
| `glob` | `pattern`, optional `path`, `include_hidden`, `include_ignored` | Checked project path discovery |
| `file_write` | `path`, `content` | Requires an effective allow decision or approval |
| `file_edit` | `path`, `hunks` (`before`, `old`, `after`, `replacement`) | Uses the exact-file `file_write` permission; every hunk must match uniquely |
| `file_delete` | `path` | Requires an effective allow decision or approval |
| `shell` | `command`, optional `timeout_ms` | Requires an effective allow decision or approval |

For `file_edit`, each `before + old + after` must occur exactly once in the
original UTF-8 file, including whitespace. Overlapping occurrences count.
For example, `aa` in `aaa` is ambiguous. Set `before` to `a` and `after`
to the empty string to select the last two characters. Only `old` is
replaced. Both context strings can be empty when `old` alone is unique.
Submit hunks in source order without overlapping their context. Combine
nearby changes in one replacement if needed. If any match fails, no hunk
is applied. The combined result must differ from the source. If the hunks
cancel each other out, Kuru reports that the file would be unchanged and
preserves the previous checkpoint for undo.

Paths are relative to the opened project capability. Absolute paths, parent
traversal and symlinks are rejected; capability-relative filesystem operations
provide containment beyond string-prefix checks. Sensitive directories such as
`.git`, `.kuru`, `.codex`, `.agents`, `.claude`, `.ssh` and credential/config
files are protected. Instruction files may be read but are protected from
mutation. Built-in UTF-8 file reads and shell streams retain a marked 2 MiB
head-and-tail excerpt after credential projection; shell stdout and stderr keep
independent budgets. MCP protocol records remain hard-bounded at 2 MiB.

By default the foreground shell stops after 30 seconds without progress from acceptance.
Each stream can renew that interval with its first 2 MiB of bytes and once
at EOF. Root exit and shrinking Windows Job membership also count. Further
output still drains into the bounded excerpt. Set `timeout_ms` (1–120,000)
for a total time limit from acceptance, including startup.

On Unix,
a registered owner retains the standard root, its fresh process group,
both pipes, and the checked workspace capability through cleanup. It signals the
remaining original group before reaping that root. While the root remains
unreaped, cleanup can inspect original-group membership and repeat a signal
after a fresh ownership check. After root
reap, observation is read-only. It then confirms group absence
before reporting normal completion. A timeout, cancellation, pipe/output
failure, or shutdown keeps its primary error. Kuru follows each owner's cleanup
through root exit, shrinking membership and confirmed absence. A stalled handoff
or cleanup stage reports uncertainty after five seconds without progress.
The independent owner remains responsible for cleanup. A delayed worker
checks for cancellation again before launch. Processes that leave the
original group are outside this control. At most
16 shell workers or unconfirmed retained process groups are admitted at once,
and capacity exhaustion is rejected immediately. An unconfirmed owner keeps its
slot until cleanup confirms root reap and process-group absence; retained
observations back off from 100 milliseconds to a one-second maximum without
abandoning ownership or using stale-PID signaling.
Windows requires the retained Job to become empty and outstanding pipe I/O
to finish cancellation.

Confirmed hook completion releases its execution-budget lease and worker
registration before returning. Confirmed shell completion also releases its
invocation hold. MCP replies release the completed operation's hold before the
calling operation returns. A refused operation whose
cleanup remains unconfirmed retains its original ownership until checked cleanup;
receiving that refusal does not establish quiescence.

`grep` and `glob` use Kuru's bundled Rust search components; they never invoke
an installed `rg` executable. They search only regular UTF-8 project files and
exclude hidden and repository-ignored paths by default. Set
`include_hidden` or `include_ignored` independently when that discovery is
intentional. Search never follows links; it caps candidate files at 10,000,
individual file snapshots at 2 MiB, matched lines at 8 KiB, and returned
matches at 2,000. A binary, unreadable, protected, linked, denied, oversized,
or over-limit target is omitted without exposing its path or content; the
result's `omitted` object counts the applicable category, including oversized
matched lines. Each discovered candidate receives its own exact native
permission evaluation. Search does not request or grant the supplied directory
as a subtree, so an allow cannot override a more-specific deny. An unresolved
foreground ask is reported in the result's omission counts and does not disclose
that candidate.

`file_read` keeps its existing text response when called with only `path`.
Supplying either `offset` or `limit` selects a page of one-based logical UTF-8
text lines. The JSON page has `text`, `offset`, `limit`, `line_count`,
`next_offset` when more lines remain, and `omitted_lines`; pass `next_offset`
as the next request's `offset`. A supplied offset or limit must be a positive
integer. Offset zero, a limit outside 1–10,000, an out-of-range page, binary
text, more than 100,000 lines, or a file over 2 MiB fails without returning
partial page metadata.

`web_fetch` checks and pins public destinations again on every redirect, up
to five hops. DNS lookup and each HTTP read can be silent for 20 seconds.
Connection setup can stall for five seconds. A progressing response can take
longer, within the 2 MiB response limit. Kuru returns up to 64 KiB of text
marked as untrusted.

When one provider response proposes several independent, already-authorized
`file_read`, `file_list`, `grep`, `glob`, or `web_fetch` calls, Kuru may run a
bounded group concurrently. It still evaluates each call's exact permission and
nested-instruction scope in provider order, reports each call with its original
ID, and returns the completed results to the provider in that original order.
`max_parallel` bounds the group. A fresh approval or instruction activation is
handled on the ordinary foreground path before later calls proceed. Writes,
shell, MCP, skill activation, cognition and unknown tools remain serial. A
permission, target, workspace or instruction change detected before a read
returns a refusal/replan result rather than exposing data under stale authority.

Each proposed call has one bounded receipt in the calling part's private
session history. A failed or denied call retains its error, and a completed
write retains its checkpoint ID even when the turn is interrupted. A stopped
read returns a cancellation in its original place in a continuing batch.
Turn interruption stops further admission and drains active work. Settled
events distinguish `cancelled`, `not_started` and `unknown`. For example, an
interrupted shell or MCP request may have changed external state before
cleanup. Kuru never automatically repeats an uncertain effect.

If a built-in shell cannot complete its normal capture or cleanup path, Kuru
returns one fixed operational category and a 4 KiB credential-projected stderr
excerpt. A pipe that has not reached EOF is reported as `stderr: <pending EOF>`;
Kuru does not return its partial bytes. These diagnostics never include the
command, stdout, native process observations, or raw error/cleanup chains. A
child that completes with a nonzero status still returns the ordinary structured
shell result with its exit code, stdout, and stderr.

Native tools and MCP calls share execution-time permission evaluation; outbound
`a2a_send` uses the same service before network dispatch. Rules match checked
native targets, configured MCP alias/original tool name, served MCP tool
name, or the outbound A2A alias. Explicit deny wins over saved grants. Unresolved asks without an attached
foreground approval channel return a typed permission-required refusal and
perform no tool effect. Workspace trust remains a separate prerequisite for
configured authority, including MCP startup. See
[tool permissions](configuration.md#tool-permissions).

The connector's guest service keeps the reviewed workspace, routes, defaults
and explicit rules. It skips the person's session and persistent grants.
An ask accepts only an exact once response. A missing reviewer or an attempt
to remember a decision leaves that guest request unauthorized. The ordinary
service retains its own grants.

The default [shell profile](configuration.md#shell-profiles) uses your process
authority. A restrictive request is checked on the final arguments after
hooks and permission review. Unavailable enforcement fails before dispatch.
The original terminal may offer one unrestricted attempt of those same
arguments. The offer distinguishes refusal to start from a possible denial
after command effects. The latter requires a failed foreground command with
permission diagnostics. Neither output nor exit status can authorize a retry.
Cancelling that review preserves the first exit and its filtered result.
The cancelled turn cannot issue the second command.
A deny, missing approval, managed profile lock or shortened or redacted
argument preview rules this out. Control clients cannot receive or delegate
this exception.

Kuru adds `kuru_shell` to restricted results and job reports, including
clipped results. Its value is `read-only`, `workspace-write`, `unrestricted
once` or `unrestricted once after possible effects`. Tool arguments cannot
select the profile. Configured MCP servers retain their own permissions.
The [Linux launch requirements](configuration.md#restrictive-profiles-on-linux)
apply equally to background and foreground commands. An unsupported host
or missing early Rust host dispatcher refuses the operation before execution.
On [Windows](configuration.md#restrictive-profiles-on-windows), an isolated
PowerShell process must complete setup before Kuru releases the command.
The initial shell has checked file commands over private handles. Windows
restricts direct project access, local services and network use throughout
the process tree. No new RPC method, listener or credential is involved.
A refusal does not return a running job handle. A one-use offer includes
the setup reason and warns that unrestricted access includes private state.

The unrestricted shell receives a finite compatibility subset of inherited
environment variables for command discovery, home/profile, temporary paths,
locale, time and standard XDG locations. It does not inherit provider or
authentication variables, proxy configuration, agent sockets, arbitrary
`KURU_*` values, or shell-startup controls. Windows additionally derives its
stock system-shell paths and omits inherited `PSModulePath`, allowing stock
PowerShell to reconstruct its standard module paths. This reduces accidental
variable disclosure; it does not contain the shell's filesystem, process, or
network authority. Before its user command, this built-in ToolHost launch
initializes the shipped `Microsoft.PowerShell.Management` and
`Microsoft.PowerShell.Utility` modules from `$PSHOME`; ordinary module
autoloading remains available. Configured stdio MCP servers keep their own
inherited environment and explicit configuration overrides.

### Hosted web search

On a search-capable ChatGPT subscription a part can propose
`web_search` with `{"query":"public release notes"}`. Kuru applies
hooks, the turn's tool budget and the [native permission rules](configuration.md#tool-permissions).
The effective query must fit in 2,048 UTF-8 bytes and contain no control
characters or recognized secrets. Check for private details before
approving the query.

A separate [Responses search request](https://developers.openai.com/api/docs/guides/tools-web-search?api-mode=responses)
uses the same account and model. It includes only the approved query,
fixed instructions and a required hosted search tool. Ordinary requests
never enable hosted tools. The part's usage ledger records this separate
invocation. A refusal, unsupported route or missing search evidence gives
a tool failure without switching routes. A rejected request has a known
failure. If the connection drops after sending, its outcome can be unknown.

One Kuru `web_search` call can involve several actions by ChatGPT,
including query expansion and page reads. Kuru's turn allowance counts
the approved request. It cannot bound those internal actions.
The [ChatGPT plan preview](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations)
excludes the public API's `max_tool_calls` field. Kuru omits it and keeps
the configured subscription transport.

The result includes `untrusted: true`, up to eight source addresses and
an optional answer from cited text. The whole result fits in 8 KiB
before the part's allowance. Repeated addresses count once. At least one
search must finish. Failed or incomplete actions supply no sources and set
`truncated`, which also records omissions. Kuru drops
addresses that do not fit. Source links grant no authority and Kuru
never follows them automatically. `web_fetch` retains its independent
permissions and network checks.

### Background commands

`shell_start` takes a single string `command`. It uses foreground shell
authority and native ownership. The launched command can stay silent
across turns. A successful response includes a session-local `handle`
and `status`. Pass only `{"handle":"…"}` to `shell_poll` or `shell_kill`.
The handle grants no access by itself. Each operation uses normal
tool hooks, permissions, budgets and receipts.

States are `starting`, `running`, `exited` (with `exit_code` and `success`),
`stopped`, `failed` and `cleanup_unconfirmed`. The last retains the slot
and native owner while cleanup remains unresolved. Polls include new
`stdout`, `stderr` and a combined `skipped_bytes` count. A slow reader can
miss output outside the two redacted 2 KiB windows. Ordinary receipt
limits may further clip these previews. The person and each permitted
part have independent read positions.

On Unix a job can keep receiving output after its shell exits while a
process in its group is still running. When no live member remains,
Kuru finishes draining the pipes after five idle seconds and reports the
shell's exit status. A detached process can outlive the job. Its later
output may be lost.

The live host tracks eight commands and can evict a confirmed terminal
entry to admit another. Session change, loss of ownership and shutdown
stop the owned trees. No saved handle can recover process control after
reopening. Replaying a completed start reuses its receipt.

Temporary workers share this eight-command limit. Their handles can
be used only by the same worker and do not appear in `/jobs`. Kuru
stops the worker's remaining commands before confirming its result.

### Public questions from parts

The native `ask_user` tool accepts a single nonempty `question` of at most
2,048 UTF-8 bytes. A tool hook may revise it before it is displayed. The
terminal accepts one nonempty answer up to 4,096 bytes. Both fields reject
control characters and detected secrets. The tool returns
`{"status":"answered","answer":"…"}`, `{"status":"dismissed"}` or
`{"status":"unavailable"}`. A missing respondent or insufficient room for
an exchange on the active turn makes the question unavailable.

The public turn records the displayed question under the asking part's
name. Only an actual answer creates a user message. Dismissal stays on the
question. Neither an unavailable question nor an interruption while
waiting invents a response. This interaction grants no permission.

### Result sizing and private recovery

Producer bounds apply before the part's result allowance. Plain file reads and
each shell stream keep independent 2 MiB redacted excerpts. Web fetch accepts
up to 2 MiB and captures up to 64 KiB of redacted UTF-8, preserving both ends.
The 10,000-entry listing, search and file page bounds above still apply.
Exceeding the 2 MiB MCP record or A2A response limit fails the call. A direct
`kuru tool` invocation uses the producer result.

The runtime gives every built-in, cognitive, peer, skill and MCP result or
error up to 8,192 UTF-8 bytes in its JSON-escaped output string, excluding the
outer quotes. On a direct consultation the mode can withhold a reply or its
author. The allowed reply stays inside `peer_send` and shares its byte limit.
Before dispatching a batch, Kuru estimates the mandatory continuation using empty
results for every proposed ID. It subtracts the mandatory input and output
reserve from the model window. When the actor can compact its history, Kuru
also reserves the configured compaction output allowance for growth of the
required summary. It divides the remainder among all calls,
using two bytes per remaining token for byte-estimated requests and one for
tokenizer estimates. The minimum allowance of 256 bytes fits essential
metadata. Normal preflight still rejects an impossible mandatory request.

Plain text cuts use `[truncated]` and a count of omitted projected bytes.
Structured cuts keep valid JSON, status, exit and cursor fields, and add
`omitted_bytes`. Short listings place filenames under `entries`. MCP
application errors carry `isError: true` and the server's projected `content`.
Paged `file_read` keeps only complete lines and computes `next_offset` and
`omitted_lines` from delivery. If even the first line cannot fit, byte
recovery is available and the line cursor stays put.

The actor-only `tool_result_read` takes a `result_id` from a cut, an optional
one-based UTF-8 byte `offset` (default 1) and optional `limit` (1–8,192,
default 8,192). It returns `text`, `offset`, `total_bytes`, `next_offset` (null
at EOF) and trailing `omitted_bytes`. Follow that cursor to avoid splitting a
character or redaction marker. The source is the producer's projected text
or serialized JSON, or the selected file text for an oversized line.
Recovery never dispatches the source tool or restores pre-redaction bytes.

Kuru keeps at most 256 captures and 32 MiB of projected payload in memory.
Oldest-first eviction, session selection and shutdown can make a reference
unavailable. Lookup also checks the exact private actor namespace and session.
A mode can withhold an ability after the original call. Every page checks
the current condition for the source tool, including both workspace and
messaging for outbound A2A. A private result reference grants no new access.
For a peer reply, each page requires the current mode to permit the reply
and any attribution in the original capture. Withheld pages return the same
unavailable result as expired references.
The current continuation alone receives a recovered page's text. Private
history and post hooks receive metadata for that read and the ordinary bounded
receipt for other calls. The complete hook request must fit 256 KiB. Later
requests use the usual context window, history and compaction rules. The
public transcript never includes these receipts or retained captures.

## Language queries

After [configuration](configuration.md#language-servers), use a project-relative
UTF-8 file up to 512 KiB. The `symbols` and `diagnostics` operations take a
path. Give `definition`, `references`, `implementation`, `type_definition` and
`hover` a one-based line and column. Columns count UTF-16 code units.

```sh
kuru tool lsp --args '{"operation":"symbols","path":"src/main.rs"}'
kuru tool lsp --args '{"operation":"hover","path":"src/main.rs","line":1,"column":4}'
```

Both `lsp` and `file_read` rules apply. Denials take priority over asks and
allows. Unattended requests that need review return `tool permission required`.
Kuru counts and omits protected, external, denied and unapproved locations,
stale paths, unsupported results and overflow. Additional diagnostic
locations are excluded and counted in `related_omitted`. Kuru replaces
absolute paths and `file:` links inside a message with `[path]` and keeps
the rest of its text. Kuru returns up
to 128 entries within 128 KiB
before normal tool redaction and projection. Server requests to apply changes
or run commands are refused.

For a matching `file_edit` or `file_write`, already authorized diagnostics
compare the checkpoint's exact UTF-8 snapshots. A warning that merely moves
line stays out of `new_diagnostics`. Comparisons require a diagnostic request
response or a publication matching the exact document version. Direct
diagnostic queries show a warning for unversioned publications because they
may describe an earlier document. A failed comparison, missing command or
unanswered permission does not undo a successful edit. No automatic
diagnostic request prompts for extra access.

Kuru speaks [LSP 3.17](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/)
over owned stdio. A session opens one document at a time and uses full or
incremental replacement. Servers can answer diagnostic requests or publish
them for the open file. Kuru rejects mismatched document versions. The
protocol has no message for having nothing to publish. If no matching
publication arrives and the server then sends nothing for three seconds,
Kuru reports that, shows the last known rows as belonging to an earlier
version, and keeps the server. Any message restarts that wait. A frame is
limited to 2 MiB. A refused request leaves the server running.

A server that has just started can answer with nothing because it has not
read the project yet. Kuru asks servers to report their work. While one
reports that it is loading, Kuru waits for it and asks again, for as long as
the reports continue. If they stop first, the result says that the server is
still loading and no edit comparison uses it. A server that reports no work
within three seconds of its first empty answer counts as loaded.
 A server that
fails, or does not answer a request, is shut down and other tools remain
available.

## Lifecycle hook protocol

Kuru writes one JSON object followed by a newline to each lifecycle hook's
stdin, then closes stdin. The version-1 request has `format`, `event`,
`invocation_id`, `actor`, optional `turn_id`, optional `call_id`, and `payload`.
Identifiers are opaque correlation values. Absent turn and call IDs are
`null`. For a tool from the offered MCP catalog a top-level
`"mcp": { "kind": "mcp", "alias": "repo", "tool": "search_files" }`
identifies the server and original name for both tool events. Other requests
omit `mcp`. A matcher selects on that identity or the non-MCP tool name
before any launch, budget charge or observation. The event payloads are

- `pre_turn`: `{ "input": string }`
- `pre_tool`: `{ "name": string, "arguments": object }`
- `speaker_selected`: `{ "speaker": string, "reason": string }`
- `post_tool`: `{ "name", "arguments", "result", "is_error" }`, using the
  same bounded credential-projected result used by runtime observations
- `post_turn`: `{ "answer": string, "outcome": "text" | "empty" }`

Configured tool hooks receive the arguments of `remember_profile` and
`memory_search`, including the rewritten values at dispatch. The tool
name cannot change. A hook may run external commands and copy its input.
Review its authority before enabling it. The search result passed to the
post-tool hook is a private receipt without retrieved text. Kuru keeps
hook outcome metadata and withholds free-form denial reasons and post-tool
annotations for both calls because they can repeat private text.

Dream `dream_suggest` calls use `pre_tool` and `post_tool` with their real
actor, invocation, and call IDs and no `turn_id`. Dreams have no `pre_turn`,
`post_turn`, or `speaker_selected` event. A dream rewrite cannot add another
tool class or bypass its proposal cap and candidate validation.

The `delegate` handoff hides its brief and result from hooks at every level.
Hooks receive `{}` for the arguments and a private result marker with the
error status. A rewrite with nonempty arguments fails before dispatch.
Tool calls inside the worker run normal tool hooks under the initiating part, with
the worker invocation and a runtime-assigned tool call ID. The original
provider ID stays in the worker transcript. A hook can see that private
tool exchange. Its annotations stay out of part memory.

A `pre_turn` rewrite value is `{ "input": string }` (1–131,072 bytes, not blank).
The final rewritten input replaces the original in every provider projection of
that turn, including later turns' public-transcript context, resumed sessions
and forks. A retry that is no longer rewritten projects its original input.
The user-facing transcript and session export keep the original; see
[lifecycle hooks](configuration.md#lifecycle-hooks).
A `pre_tool` rewrite value is `{ "name": string, "arguments": object }`, where
`name` must repeat the proposed tool name exactly, including the `mcp_…`
provider name for MCP calls. Only `arguments` may change. Keep `mcp` outside
the rewrite value. A different `name` is an invalid response.

The command must write exactly one JSON response and no trailing value. Pre
events accept `{ "decision": "allow" }`,
`{ "decision": "deny", "reason": string? }`, or
`{ "decision": "rewrite", "value": object }`. Speaker selection accepts
`{ "decision": "observe" }` or `{ "decision": "stop", "reason": string? }`;
neither response can name another actor. Post events accept `observe` or
`annotate` with an annotation string. Denial reasons and annotations redact
recognized credentials and escape terminal controls. Unknown fields, malformed
or trailing
JSON, invalid UTF-8, an event-incompatible decision, a failed exit status, or a
size or time violation fails that hook. Pre and speaker failures stop dispatch;
post failures are recorded separately and the remaining post chain continues.

Hook events expose only event type, configured ordinal, invocation/turn/call
correlation, and outcome classification: `allowed`, `rewritten`, `denied`,
`observed`, `stopped`, `annotated`, `failed`, or `suppressed` (a configured hook
not run below an owned hook launch). They never expose the command, its
arguments, stdin, stdout, stderr, rewritten value, result body, or annotation
body. Recognized credentials are projected before a post-tool result reaches a
hook, but an approved hook still has ordinary process authority and is not
sandboxed. See [lifecycle hooks](configuration.md#lifecycle-hooks) for bounds,
trust, ordering, cancellation, and direct-command scope.

Before a built-in file, shell, or MCP result crosses into the CLI or runtime,
Kuru projects a finite set of recognizable credential forms to
`[REDACTED:recognized-secret]`. It recognizes Basic/Bearer Authorization and
Proxy-Authorization values; OpenAI `sk-svcacct-`, `sk-proj-`, then `sk-`
prefixes, longest first, with at least 16 token bytes after that prefix;
GitHub (`ghp_`, `github_pat_`, `gho_`, `ghu_`, `ghs_`, `ghr_`)
forms with at least 8 following token bytes; Slack `xox*` and GitLab `glpat-`
forms with at least 16 following token bytes; and exact-length AWS
(`AKIA`/`ASIA` plus exactly 16 uppercase-alphanumeric bytes) token shapes;
supported PEM private-key blocks; JWT-shaped values with a base64url JSON-object
header containing a nonempty `alg` field and three base64url segments; and URL
userinfo of the form `scheme://user:password@host` for bounded RFC-style
schemes (`[A-Za-z][A-Za-z0-9+.-]*://`), including custom schemes and mixed-case
spellings. Exact contextual sensitive field names include `api_key`,
`password`, `refresh_token`, bare `token`, and bare `secret`.
Those local heuristic floors reduce accidental matches; they do not validate a
credential. Exact sensitive JSON fields have their whole
value replaced, including non-string values, while other JSON strings and plain
text retain unmatched bytes. AWS matching uses its uppercase-alphanumeric token
alphabet for the trailing boundary, so a following lowercase byte is outside that
token shape. Ordinary dotted text, malformed or short JWT-like values, URLs
without userinfo, and names such as `tokenize` or `secretary` remain unchanged.

This projects returned results, actionable MCP application errors and outward
tool-failure details, including error formatting and source chains. It
does not inspect credential stores or enumerate environment values, alter tool
arguments or file writes, rewrite source files or earlier history, or impose a
new combined result limit. Unknown, encoded, split, transformed, or future
credential formats can remain visible, and ordinary source text can be matched
by a documented form; tool results are not byte-exact backups. Stdio MCP stderr
uses the same finite scanner before Kuru retains a bounded, terminal-escaped
tail for direct human diagnostics. Ordinary server-authored text can remain;
the tail is not sent to models, runtime events, or memory.

## Messaging account policy

The `kuru-gateway` package checks authenticated platform IDs before any
project is opened. This section describes the internal adapter contract.
It does not enable any network connection.

A platform's installed bot identity scopes the sender and room IDs.
Keep threads separate. A group must be enabled locally and its sender
must address the bot. A comma or colon may follow the mention. Ignore unrelated traffic before recording anything.
An unknown account can receive at most one active code per installation.
A code lasts 15 minutes and only a local pairing decision can consume it.
A new installation cannot reuse an earlier bot's pairings. Keep the ID
of the invitation message and refuse any retry of it. A message must be
newer than the local pairing, any group enablement and any manual change
of session. If they fall in the same second, ask the sender to resend.
Allocating a fresh session for the first message keeps that message eligible.

Pairing binds one workspace. Recording the person's own account and
authorizing an approver are independent choices. Permit at most one
approver per workspace and installation, paired from a direct room.
Recheck the sender and the current pairing before acting on an answer.

The first message in each authorized conversation requires a notice about
memory retention, platform visibility and any group audience. Only a
successful send can settle its ticket. An empty session binding asks the
driver for a new session. Record its ID before submitting a prompt. To use
an existing session, the local interface must show the destination and
audience and obtain confirmation for that exact review. A session cannot
serve another binding in the same project.

Before dispatch, pin the platform delivery to this binding in a separate
private record. It holds up to 512 recent delivery IDs, binding IDs and
original event timestamps. Reject events more than 24 hours old or over
five minutes ahead of the local clock. At capacity retire the oldest
whole second and reject later arrivals for that second or earlier. A retry
may reach the same session journal but cannot follow a redirected room or
re-paired account into a new conversation.

Load and publish the private access record under a lock. Reject invalid
versions, cross-references, duplicate authority or oversized data. Keep
operator tokens and message text out of the record. Recheck a target
after releasing the lock, including before delivery of a reply.
Revocation invalidates the account's bindings and pending access.
Disabling a group removes only its room and thread bindings.
Threads need no local approval, so they can fill the 64 KiB record. A
change that would not fit then retires thread bindings, starting with the
account that has the most. Within it, one whose notice was never delivered
goes first, then the oldest. The next message in a retired thread gets a
new notice and a fresh session. Direct and room bindings are never retired
this way.

### Local administration

Use `kuru gateway list` to inspect installation IDs, pending codes and
pairings without accessing credentials. A busy access record means another
operation may still be publishing. Retry the list. If delivery checks are
unavailable, Kuru can still show the access record but blocks dispatch.

Pipe a token from a secret manager
to `kuru gateway add PLATFORM`, where `PLATFORM` is `telegram`, `discord`
or `slack`. Supply a single bot token line, plus one app token line for
Slack. Terminal input and invalid credentials are refused before any
credential service operation. Keep tokens out of arguments, repositories,
session memory and diagnostic logs.

Each data directory names one native credential per platform. Repeating
`add` rotates it. Removing it with `kuru gateway remove PLATFORM` retains
the account book. Stop the receiver for either change. Keep using the same
private `--data-dir`. Moving to a newly created directory requires new
credentials. Keep the delivery records beside the account book. An
unavailable or corrupt record blocks dispatch. You can still revoke
accounts with a damaged delivery record.

Pair only with a project whose approved tools and shared memory the
sender can use. Allowed commands can affect the host. Replies may draw
on project files or shared notes even when the session is new.

1. Verify the platform, installation and sender ID in `gateway list`.
2. Run `kuru -C PROJECT gateway pair CODE` once before expiry. Add `--own`
   only for your account and `--approve` only if you intend to answer
   requests through its private chat. That option needs a code issued in
   the direct chat. Let an outstanding group code expire first. Guests
   never use your saved grants.
3. To allow a specific group, use `kuru gateway group enable PLATFORM INSTALLATION ROOM`.
   For example, `kuru gateway group enable telegram 12345 -67890` admits
   addressed messages in that group. Replace `enable` with `disable` to
   stop them and retire the group's bindings.
4. For a disclosed conversation, `kuru -C PROJECT gateway bind BINDING SESSION`
   shows the account, room, destination, workspace and audience. Confirm
   only when the operator and everyone receiving replies may see facts
   from the existing conversation. Repeat the review if its destination
   or binding changes. The command requires a local terminal.
5. Run `kuru gateway revoke PAIRING` to remove that sender's access,
   including all bindings. Stored conversations and messages the platform
   already has remain until removed separately.

### Foreground receiver

Start `kuru gateway run` to connect saved Telegram, Discord and Slack accounts.
To use only a single installation without reading or updating native credentials,
pipe its token to `kuru gateway run --token-stdin PLATFORM`. Use `telegram`,
`discord` or `slack`. For Slack supply the bot and app tokens on separate lines.

Use `kuru gateway status` even while a platform is offline. A lock held by
the receiver distinguishes live entries from stale files. A rejected bot
does not stop the other accounts. A degraded entry gives a reason, such as
a platform rate limit, an uncertain reply or a credential that needs
replacement. A stopped entry has no active connection. Press Ctrl+C to
cancel work and release ownership before replacing credentials.
Each [local user](../apps/kuru-docs/concepts/data-privacy.md#local-user-profiles)
has separate credentials, pairings, sessions and receiver status. Add
`--profile NAME` to run or inspect the gateway for another one.

When a platform throttles a poll or a connection attempt, Kuru waits
at least the interval the service supplied. This includes a long Discord
session reset. Other accounts keep running and Ctrl+C interrupts the
wait. For an explicitly refused text reply, Kuru may retry the affected
part once if the platform asks it to wait two minutes or less. A longer
wait stops that reply. Kuru never repeats an uncertain send.

The first authorized message must receive a retention and audience
notice before Kuru opens the project. Send `kuru status` to see the
notice again. Conversation text goes through ordinary model, hook and
permission checks. It cannot select a slash command or change projects.
The original message and answer are visible with their source in the
local transcript and export. Replies never include private actor events.
Gateway turns withhold cross-session summaries. Guests and groups also
withhold personal memory. Shared project notes can still inform replies.
An authorized photo uses the same checked image path as a local attachment.
Choose an image-capable subscription model, or use text on the API-key and
demo routes. An unsupported photo never submits its caption as a text turn.
When Kuru scales a photo to fit 2048 by 2048 pixels, the gateway appends
the original and reduced sizes to the new reply in the same conversation.
This leaves the caption, stored answer and voice reading unchanged.
Recovering an earlier result does not repeat the size notice.

A scheduled check-in uses the same sender and visibility rules. Only a
recorded opt-in for that exact destination can authorize it. The
`checkin` permission selector can veto it. The purpose is text only and
an action needing a new approval is refused. The session records the
scheduled origin separately from the purpose. Its turn ID is distinct
from a received message with the same platform identifiers.

If the bound session is already open, the receiver asks its idle terminal
or `kuru control host` to run just that delivery. The local connection
checks the receiver, binding, project and current workspace permissions.
An ordinary control relay cannot submit a platform delivery. If the driver
is busy or unavailable, Kuru does not open a second session or queue the
message behind other work.

With `--own`, the sender can use applicable temporary grants held by that
session. A guest needs separate approval even when the person has already
allowed a matching action for the session. Ordinary control clients cannot
answer the platform's tool questions. A disconnected receiver cancels the
pending request. Check the project before retrying an interrupted action.

For a pending tool call the designated approver can send `kuru allow ID`
or `kuru deny ID` in the same direct conversation. The complete ID, current
pairing, installation and workspace must all match. A stale or ambiguous
answer cannot grant access. If a review cannot be offered or the queue
fills before a valid answer arrives, the tool remains unapproved.

If a session is busy, its checkout changes or an effect is uncertain,
inspect that session locally before resending. Each distinct message can
start a new turn. An exact repeat can return a proven completed answer
without model discovery or repeated tool execution. Confirmation of a
platform send is separate from the stored turn.

### Gateway voice

Speech is off by default. The foreground receiver selects
`--voice input` or `--voice both` for that run. Startup, the first
audience notice and the reply to `kuru status` name the local source.
The authorized download and decoded mono audio are each limited to
8 MiB. Kuru uses its bundled English recognition model and submits
the transcript through the session driver as ordinary conversation.
Captions are ignored. An unsupported recording never falls back to its
caption or another provider. Only typed input can answer an approval.

With `both`, after confirming every text chunk, Kuru reads the new
public answer locally with Flite and uploads a WAV to the same destination.
The speaker number follows the session roster and selects one of two
voices. Reused or shortened answers, review prompts and diagnostic
messages are skipped. The audio limit is 8 MiB. The gateway rechecks
access before sending and leaves an uncertain upload for inspection.
For each platform the 35-second upload limit applies to a pause in data
transfer, so a larger reply can take longer while data keeps moving.
Local history and exports keep the text. The platform and the people in
the conversation can retain the recordings.

### Platform payloads

Use the authenticated bot account as the installation identity. For Slack,
include the team returned by `auth.test`. Keep the original message time
across retries, never the receiver's reconnect time.

| Platform | Eligible messages | Reply format |
| --- | --- | --- |
| [Telegram Bot API](https://core.telegram.org/bots/api) | A private message from the same account as the room, or a group message beginning with `/ask@BotName` or `@BotName`. The [explicit command](https://core.telegram.org/bots/faq#what-messages-will-my-bot-get) works with group privacy enabled. Ignore edits, channels and anonymous senders. | Plain `sendMessage` with the original chat and topic, up to 4,096 UTF-16 units per part. Turn off link previews. A reply chain outside a topic belongs to its whole chat, even though Telegram gives it a thread ID. |
| [Discord Gateway](https://docs.discord.com/developers/events/gateway) | A verified one-to-one DM or an explicitly addressed guild message. Verify the private channel and its sole recipient. Exclude webhooks and group DMs. | [Create Message](https://docs.discord.com/developers/resources/message#create-message) in the same channel with a nonce per chunk, mention parsing disabled, embeds suppressed and at most 2,000 UTF-16 units per part. |
| [Slack Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode/) | A direct `message.im`, or an [app mention](https://docs.slack.dev/reference/events/app_mention/) beginning with the installed bot's mention. Check the team and retain the thread. | [chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage/) with escaped text, at most 4,000 UTF-16 units per part. Disable markup and link and media previews. |

The decoder never fetches files. A recognized image or voice reference still
needs authorization before the transport can fetch it. For a [Slack file](https://docs.slack.dev/reference/objects/file-object/),
accept its authenticated `url_private` when `url_private_download` is absent.
A different file kind must produce an unsupported outcome. A response can acknowledge a send only
for the expected room and thread. An explicit rate limit can carry a retry interval.
Treat an ambiguous send as uncertain and report it instead of repeating it.

### Scheduled senders

A running gateway checks for due plans at minute intervals on its existing
platform connections. With `--token-stdin`, check-ins for every other
account wait until that receiver releases the profile. On Telegram the
receiver first waits for the inbox to clear so a held stop request can
take effect. Kuru saves authorized stops before attempting the first
audience notice. Confirmation and ordinary conversation still require
successful disclosure. Ordinary messages keep their own review path.
A scheduled turn never asks a reviewer for approval.

A single local dispatch lease covers reservation, generation and sending.
The session driver checks the current sender, workspace, session, purpose,
attempt and lease again before admitting work. An open terminal can keep
its session and draft during the handoff. A failed handoff leaves the
attempt blocked. A schedule cannot start a second driver in its place.

Only one complete, new public text message is eligible. An answer that
requires permission, uses a denied tool, is truncated or needs several
platform messages stays local. Immediately before sending, the dispatcher
rechecks consent, destination and limits and records a charge. A lost
confirmation remains uncertain and counts toward the cap. Neither a
reconnect nor a rate limit retries that attempt.

[Enrollment](usage.md#scheduling-a-check-in) is specific to one disclosed
binding, its paired sender, project and session. A user's first confirmation
installs a wake-up with the selected profile and data directory. It passes
an opaque registration key, without the purpose, room, session or secrets.
The private record retains the selected personal and managed settings paths.
A stale key cannot start work. Removing the last plan disables delivery
before removing the OS job. If cleanup fails, repeat the off command.

The scheduler starts the installed executable by path. For
[Homebrew](https://docs.brew.sh/Formula-Cookbook) or
[mise](https://mise.jdx.dev/ide-integration.html), Kuru accepts a stable
alias only if it resolves to the same executable at enrollment. A pinned
version without such an alias keeps its explicit path.

A short-lived sender holds the same receiver lease as the live gateway and
checks the account against the saved destination. Telegram uses
[`getMe`](https://core.telegram.org/bots/api#getme), Slack uses
[`auth.test`](https://docs.slack.dev/reference/methods/auth.test/), and
Discord checks the bot through [Get Current User](https://docs.discord.com/developers/resources/user#get-current-user).
The sender never starts Socket Mode or the Discord Gateway. A new sender
cannot recover missed replies through those streams. Keep the live gateway
running for replies, or stop a schedule locally with `kuru gateway checkins off`
and its binding ID.

Before generation and again before sending, the Telegram sender asks
for up to 100 pending updates from
[offset zero](https://core.telegram.org/bots/api#getupdates) with no long
poll. It passes only addressed stop requests to the authorization check.
The scan leaves every update pending for the normal receiver, including
ordinary questions. A full or malformed page can hide a stop request, so
delivery must wait for a live receiver to clear the backlog.

### Socket progress

Slack and Discord allow 15 seconds to connect. The WebSocket upgrade, opening
greeting and each write then get separate 15-second inactivity checks. Bytes
transferred during a slow exchange renew the wait. Control frames alone cannot
stand in for a greeting. After 45 seconds of silence on an established Slack
connection, Kuru sends a ping and waits for a response. Discord uses its own
heartbeat interval and acknowledgement deadline.

### Slack transport

Use a single Slack workspace installation and a dedicated Socket Mode app.
The bot token identifies the team and bot user through [`auth.test`](https://docs.slack.dev/reference/methods/auth.test/).
The app token opens [Socket Mode](https://docs.slack.dev/reference/methods/apps.connections.open/). Kuru accepts only events
for that socket's app, workspace and bot authorization. For setup and
scopes see [Chat from Slack](../apps/kuru-docs/reference/commands.md#chat-from-slack).

Socket delivery and local admission are separate. Kuru acknowledges an
accepted envelope once the event enters a bounded queue of eight. It
also acknowledges unrelated envelopes without starting turns. On overflow
it closes the socket without acknowledging the extra message. After a
disconnect, an event can be missed. If Slack redelivers it, Kuru checks
the event ID regardless of the new envelope ID. An exact completed turn
can provide a reply without another tool call.

Kuru uses a bot token only for its Web API requests and private downloads
from the selected workspace on `files.slack.com`. Downloads must be complete
and within 20 MiB or the caller's smaller limit. When sending approved
audio, the transport needs `files:write`. It obtains an
[upload ticket](https://docs.slack.dev/reference/methods/files.getUploadURLExternal/), sends up to 8 MiB of WAV data to that address
without either token, then [shares the file](https://docs.slack.dev/reference/methods/files.completeUploadExternal/) in the selected
room and thread. A missing or mismatched confirmation is uncertain.

### Discord transport

The Discord client uses [Gateway v10](https://docs.discord.com/developers/events/gateway)
for events and the [HTTP API](https://docs.discord.com/developers/reference)
for delivery. Use a bot account. Give it [permission](https://docs.discord.com/developers/topics/permissions)
to view the intended channel and send messages there. Thread replies require permission to send
messages in threads. File replies also need permission to attach files.
Kuru requests only direct messages and guild messages. A direct message
or a message mentioning the bot is available without enabling the privileged
[message content intent](https://docs.discord.com/developers/events/gateway#message-content-intent).
In a server, put the mention first. Kuru verifies the recipient of a direct
message with Discord before classifying it as private. Pair the account
in a direct message first. Enable a server channel or thread locally with
`kuru gateway group enable discord BOT_USER_ID CHANNEL_ID`. Discord uses
a distinct ID for each thread. Send the leading bot mention in the enabled
channel. A question goes to its approver's authorized direct room even
when the turn came from the server. Revocation during a quiet review
closes the question without granting permission.

The client runs one Gateway session. It sends heartbeats during long turns.
It can queue eight messages and hold one more while disconnected. When
space returns it tries to [resume](https://docs.discord.com/developers/events/gateway#resuming)
from the retained sequence. Connection failures back off and retry that
sequence. After a reported outage, the receiver waits for Discord's
`RESUMED` event and processes queued messages before checking for due
check-ins. A replayed message alone cannot restart scheduled contact.
A temporary failure to check a DM's recipient keeps the message
pending and private. If Discord expires the session, Kuru reports the gap
and reconnects. Messages sent during that gap can be lost. Kuru does not
save the socket token, sequence or resume address in conversation memory.

Only the selected bot can post a reply. Each text part carries a nonce.
Discord can report a [retry delay](https://docs.discord.com/developers/topics/rate-limits)
for a refused request. A missing acknowledgement leaves delivery uncertain.
The client never automatically repeats that POST. An authorized download
uses a matching Discord attachment URL with no bot authorization header.
Downloads are limited to 20 MiB or the caller's smaller limit. An optional
audio reply goes back to the same channel as `reply.wav`, up to 8 MiB.

### Telegram transport

Telegram places the bot token in the request path. The transport connects
only to the [Telegram Bot API](https://core.telegram.org/bots/api), without
a proxy, redirect or automatic retry. Never log a URL, token, request body
or server error. The adapter returns short local failure categories.

[Long polling](https://core.telegram.org/bots/api#getupdates) asks for up
to eight message updates with a 20-second wait. Each update carries the
offset that acknowledges it on the next poll. Advance only after handling
that update. A pending tool review keeps its original offset, so a later
answer on the same page cannot confirm unfinished work. A full page or a
changed sequence pauses intake until the review ends. Return to zero at
startup, after an empty page confirms the last batch, if the clock moves
backward or when pending updates are a day old. Telegram expires old
updates and can restart the sequence at a lower ID after inactivity.
A malformed message with a valid sequence can be skipped. An invalid
batch, conflicting receiver or outage leaves the cursor with the caller.
A connection gets ten seconds to open and each response can
go silent for 35 seconds. Poll envelopes have a 1 MiB limit and other
JSON responses have a 128 KiB limit.

Only a [topic message](https://core.telegram.org/bots/api#message) binds
the conversation to a topic. Ordinary group replies stay in the group
even if Telegram includes a reply thread ID.

For a long reply, send the parts in order and check each acknowledgement.
A rate limit applies to the current part. Wait before trying that part
again. Stop on an uncertain send and report it locally. Replaying an
earlier part can produce duplicate messages.

After authorization, [getFile](https://core.telegram.org/bots/api#getfile)
checks the bot, stable [file identity](https://core.telegram.org/bots/api#file),
download path and byte count. Telegram can rotate the download handle.
A partial response is refused even on a successful HTTP status. The
caller can lower the 20 MiB transport ceiling. An explicit reply accepts
up to 8 MiB and uses [sendDocument](https://core.telegram.org/bots/api#senddocument)
with the fixed filename `reply.wav`. A transfer can take more than 35 seconds
while progress continues. A pause of 35 seconds ends the wait. Speech
processing and the choice to send audio belong to the caller.

## Session control

Start `kuru control host` with the project and provider you would use for a
normal turn. Add `--resume SESSION_ID` to reopen a saved session. The process
holds one ordinary driver claim and uses the project's reviewed authority.
It reads one client from stdin and writes only protocol frames to stdout.
Start another process in the same project and data directory with
`kuru control attach SESSION_ID` to watch that host. A relay connects over
an owner-private Unix socket or Windows named pipe. It opens no second
driver, provider or network listener. A private record under the data
directory binds the project, session and random server instance. Peers
verify separate per-host secrets before the relay forwards your first
frame. Keep this record private.

An interactive `kuru` session already hosts the same endpoint. Type
`/clients` for the session ID and current connections. The terminal is
the original client and handles complete tool and instruction reviews.
`/clients allow ID` and `/clients revoke ID` change one relay's drive
permission like `client.drive`. An attached client can never enter terminal
commands by sending a prompt. A session switch requires other clients
to detach and creates a fresh endpoint. Drive grants end on disconnect.
[Terminal controls](usage.md#attach-to-a-running-session) describe quitting
and draft ownership.

Use JSON-RPC 2.0, one UTF-8 object and a newline per message, at most 512 KiB
including the newline. Use an integer or a string up to 128 bytes for
`id`. Parameters are objects. Send the hello within ten seconds of
connection. For example, send these three lines to the host.

```jsonl
{"jsonrpc":"2.0","id":1,"method":"control.hello","params":{"version":1}}
{"jsonrpc":"2.0","id":2,"method":"turn.submit","params":{"prompt":"Explain this project."}}
{"jsonrpc":"2.0","id":3,"method":"session.snapshot"}
```

The first response contains `version`, `session`, the connection's `client`
ID and a `submit` flag. Incompatible versions get error `-32001` and a
disconnect. While the host manages sessions, is closing or has 16 clients,
an attaching client gets `-32004` and a disconnect. Try again after that.
The original client may drive the session. An attached client
starts as an observer, even with `human_present: true`. Only the original
client can call `client.list` to see connection IDs and their `submit` flags
and `client.drive` to change another connection's flag. After checking the
ID with the other client, substitute its ID in this example.

```jsonl
{"jsonrpc":"2.0","id":4,"method":"client.drive","params":{"client":"63f66035-a9fe-4ef1-8714-e9769f6929a5","enabled":true}}
```

A drive grant lets that connection send prompts and interrupt any active
turn. Set `enabled` to false to withdraw its waiting prompts and revoke
access. Reconnecting gives the client a new ID with observer access.
Missing authority returns `-32003`, invalid parameters return `-32602` and
unknown methods return `-32601`.

### Reviewing a request

By default no connection can approve anything. When starting a host, choose
which questions the original client can answer. Use these flags only with
a client you trust to show the full request and carry out your decision.

| Host option | Decisions |
| --- | --- |
| `--review-tools once` | Allow this tool invocation once or deny it |
| `--review-tools grants` | Also allow a matching scope for the session or persist that grant |
| `--review-instructions` | Review project instructions and skill material separately from tool permissions |

Include `review_bytes` in `control.hello` with the maximum size of a complete
review you can display, measured in UTF-8 bytes of the compact JSON params.
For example, use `{"version":1,"review_bytes":65536}`. The reply includes
`review` with the connection's `tools` and `instructions` authority, and
`review_bytes` capped at 524160. Zero or absent means no offers. Neither
a drive grant nor the reported capacity grants review authority.

Only eligible clients get a private `control.review` notification. Display
the complete question before asking for a decision. Keep its `request`
and `turn` IDs. Treat text in the question as untrusted display data.

- For `kind` of `tool`, show `label`, `scope`, `preview` and whether
  a remembered grant would cover the `whole_tool`. Possible choices are
  `once`, `session`, `always` and `deny`. Some file scopes are too long or
  too sensitive to show in full. Only an interactive terminal is asked about
  those, for a single use. Other clients get no question.
- For `kind` of `instructions`, show the whole `manifest`. Possible choices
  are `trust_once`, `trust_persist` and `reject`. Review of new instructions
  preserves the normal checks and replanning before a mutation.

Send only a decision from the offered `choices`. An original tool reviewer
can also delegate this one request to one other connected client with room
for it. The other client can only choose `once` or `deny`. For example, the
original sends the first line and the delegate answers with the second,
substituting their actual IDs.

```jsonl
{"jsonrpc":"2.0","id":5,"method":"review.delegate","params":{"request":"7c4830d3-211a-4c26-b1da-2b98e04b1644","client":"63f66035-a9fe-4ef1-8714-e9769f6929a5"}}
{"jsonrpc":"2.0","id":6,"method":"review.answer","params":{"request":"7c4830d3-211a-4c26-b1da-2b98e04b1644","decision":"once"}}
```

The first accepted answer goes to the existing evaluator. Everyone offered
the question receives `control.review_closed` with the request ID. Disable
the choices immediately on closure. Stale or unauthorized answers get
`-32003`. No questions appear in public events, snapshots or reconnects.
If no eligible client remains, the request proceeds without approval.
Existing denials still apply. A successful reply acknowledges the decision.
Wait for the tool result to learn whether the action succeeded.

### Managing saved sessions

Only the original client can manage sessions. Wait for the driver to be
idle. An input grant never grants access to the project catalog.

- `session.list` returns up to 32 `sessions`, a `total` and a `next` value.
  Each entry has `session`, `mode`, `label`, `state`, `head` and `pending`.
  Pass the entire non-null `next` value as `after` to continue. If the
  revision changes, start a new list.
- `session.rename` takes a `session` and a `label`. `session.remove` and
  `session.restore` take a `session`. These return the affected `session`
  and its `state`. Select a different session before removing the current
  one. A removed session must be restored before you can resume it.
- `session.create` takes no parameters. `session.resume` takes a `session`.
  `session.fork` takes a `session`, a saved `node` and an optional `label`.
  Each selects a session and returns its ID as `session`, the current
  `client` ID and a `snapshot`. Replace the old view and cursor with this
  snapshot. On a switch the host retires the old endpoint and publishes a
  fresh generation before replying. Reconnect other clients by the new ID.
- `session.close` takes no parameters, replies with `{"closed":true}` and
  disconnects. The session stays saved. Detach instead to leave another
  client connected.

Selection and close require all other clients to detach first. An unauthorized
request or refused close gets `-32003`. Invalid arguments get `-32602`.
A busy driver, stale cursor or unavailable session operation gets `-32004`.

```jsonl
{"jsonrpc":"2.0","id":10,"method":"session.list"}
{"jsonrpc":"2.0","id":11,"method":"session.create"}
```

### Driving a session

- Send `turn.submit` with a nonblank `prompt` up to 131072 UTF-8 bytes.
  A reply with `queued: false` means the driver accepted that `turn` ID.
  With `queued: true`, keep a local draft until its disposition arrives.
  Waiting prompts run in order, one turn at a time.
- To offer plain text to an active turn, send `turn.add` with its `turn`
  ID and a `prompt`. An accepted offer is queued. At the next eligible
  request boundary it can join that turn. Unused additions after success
  run as separate turns ahead of ordinary waiting prompts, in offer order.
  A stale target, a full queue (64 entries), exhausted receipt capacity
  or unavailable input returns `-32004`.
- Only the sender gets a `control.disposition` with the proposed `id`
  and a `status`. With `added`, the text joined the active turn. With
  `admitted`, a new turn owns the text under that ID. With `returned`,
  keep the unsent draft. A cancelled or failed turn returns all remaining
  drafts to their respective senders.
- Send `turn.cancel` with a `turn` ID. The response says whether an
  interruption was `requested`. A stale request leaves later turns alone.
  Wait for the terminal event before assuming an interruption succeeded.

### Watching and detaching

- The hello response is followed by a `control.snapshot` notification.
  `session.snapshot` returns the current state and moves this connection's
  cursor to its `seq`. State includes the host `generation`, session, active
  turn, provisional progress, latest settlement and last available public
  answer. Null means unavailable. Reconnect with `after` set to the last
  observed sequence number and the corresponding `generation` in the hello.
- Keep stdin open to watch `control.event`
  notifications. Each carries `seq`, `turn`, `kind` and `detail`. Kinds are
  `access` (drive changes), `queue` (ordered IDs, sender IDs and input
  flags, also in snapshots), `started`, `status` (including tool start
  and outcome), `snapshot`
  (replace the provisional answer), `gap` (upstream omissions) and
  `terminal`. Only the terminal status settles a turn. Completion includes
  projected answer text, truncation indicator and input and output token
  counts. The text preview limit is 32 KiB. Use `kuru sessions export` for
  the committed public transcript.
- After a cursor mismatch or an overrun of the 64-event buffer, expect
  `control.gap` followed by a fresh `control.snapshot`. The host discards
  missed events. Handshake reads and outgoing frames can take longer than
  ten seconds while bytes keep moving. Ten seconds without progress or
  a stalled final flush disconnects only that client. Ordinary idle reads
  have no such deadline. Up to 16 clients may be attached.
- Send `session.detach` with no parameters to leave and get your `unsent`
  IDs. Closing stdin also detaches and withdraws waiting prompts.
  `kuru control attach` exits with an error if the host leaves before it
  has answered every message you sent. After a lost connection, check the session before resending a draft whose
  outcome is unknown. The host keeps an admitted turn through settlement and
  exits after the last client and last turn finish. A new host starts a
  new generation.
- Press Ctrl-C or send an interrupt to the host process to stop it. The host
  drops waiting prompts, disconnects every client, cancels the active turn
  and exits once that turn has settled as interrupted.

## MCP

### Serve a pool over stdio

Point the MCP client's executable at `kuru` with arguments
`["-C", "/absolute/path/to/project", "mcp", "serve"]`. The client owns
the child process. Kuru reads newline-delimited JSON-RPC from stdin,
writes only protocol messages to stdout and opens no port. Close stdin or
interrupt the server to stop it. Pending work drains before exit.
Each successful write renews the 60-second output silence limit. Each reply
occupies one complete frame while the active tool keeps running. Check the
child's stderr for local diagnostics if a tool reports that it is unavailable.

The read-only `pool_state` tool takes an empty object. It returns the
selected mode, active and archived parts (ID, name, role and active flag),
and each relationship's kind and member IDs. A new workspace returns the
mode's initial roster. If legacy memory awaits import, open the project
once in Kuru first. Inspection cannot import it or assume the initial
roster. The tool starts no session or model request. Private
notes, modeled state, instructions, reasoning and conversation history stay
out of the result. A response beyond the inventory or frame limits fails
without yielding a partial roster.

Allow inspection only for clients you trust with these names and roles.
Add the following rule to your existing permission array to enable it.

```toml
[[permissions]]
action = "allow"
selector = { kind = "mcp_server", name = "pool_state" }
```

Review project configuration with `kuru trust status` and approve the
workspace separately before starting the child. An unmatched rule asks.
The client cannot grant its own request, so an ask without a saved grant
returns `permission_required`. A deny hides the tool and blocks direct
calls, even with a prior grant. Outbound MCP aliases confer no inbound
authority. Restart the child after changing rules.

An independent rule for `ask_pool` lets a client start a real conversation.
Grant it only to a client you trust to spend provider quota and run a turn
in this project. The usual hooks, instructions, budgets and tool permissions
apply. Review the same workspace authority you would for `kuru run` before
starting the server. A tool that still needs approval inside the turn
remains unavailable to the unattended caller.

```toml
[[permissions]]
action = "allow"
selector = { kind = "mcp_server", name = "ask_pool" }
```

Call `ask_pool` with `{"prompt":"What changed in the migration?"}`.
A nonblank prompt may contain up to 131072 UTF-8 bytes. Add `part` with
an active part's name or ID to address it. Omit `session` for a new
conversation. Pass back the returned `session` to continue it in this
checkout, including after restarting the client. Local conversations and
sessions already being driven are unavailable.

A completed turn returns `answer`, `speaker`, `session`, `turn`,
`response_outcome`, `limited`, `limit_reasons`, `input_tokens` and
`output_tokens`. The answer uses the public text filter. Its `truncated`
flag indicates clipping at 128 KiB. The result omits the private event trace.
If cleanup fails after a committed turn or confirmed delivery, the child
reports the failure on stderr and still returns the result. Keep the session
ID and continue that conversation to avoid repeating the work.

To hand one part or relationship a message, allow `remember` separately.
Any client you launch under that permission can send outside mail. The
recipient alone can decide to keep a note. Granting delivery allows new
private history entries even when conversation turns are disabled.

```toml
[[permissions]]
action = "allow"
selector = { kind = "mcp_server", name = "remember" }
```

For example, if `pool_state` lists Ego in your Freudian pool, send these
arguments to `remember`.

```json
{
  "recipient": "Ego",
  "message": "The migration stopped while copying index 17.",
  "delivery_id": "migration-042-index-17"
}
```

Use an active ID, a unique part name or a whole relationship object
(`kind` and `members`) from the roster. Include a nonblank `message` of
up to 32768 UTF-8 bytes and a unique `delivery_id` of up to 128 bytes.
Pass an earlier MCP `session` or omit it to open a conversation for the
delivery. A successful result contains only `delivered: true` and the
`session`. Use that session with `ask_pool` for a follow-up. Delivery
itself calls no model and makes no promise that a note will be kept.

For a file-defined mode, open the reviewed mode in Kuru before the first
delivery. An existing conversation keeps its saved mode even if the launch
default changes. If a definition is missing or has changed, restore the
reviewed files or reopen the mode to check its roster before sending new
mail. Delivery cannot adopt a new definition or move private history.

The recipient sees an untrusted outside message with the client's
self-reported name. Private history and full memory exports retain both.
Give the name and version in `clientInfo` during initialization or in
`params._meta["io.modelcontextprotocol/clientInfo"]` on each stateless
delivery. The name never grants access.

If a reply is lost or uncertain, retry with the same client name and
identical arguments, including the original presence or absence of
`session`. Kuru checks the delivery record and returns the existing
receipt without another copy. Reusing a delivery ID for different mail
in that conversation fails. A new ID requests a new delivery.

Wait for a call to settle before submitting another. To cancel, send
`notifications/cancelled` with the outstanding request ID. Interrupting or
closing the client also cancels work. Kuru drains the turn and its owned
processes before releasing the session. An interrupted call may already have
caused external effects. Check the conversation before repeating a request.

Clients using the [per-request protocol](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
include `io.modelcontextprotocol/protocolVersion` set to `2026-07-28`
and an object under `io.modelcontextprotocol/clientCapabilities` in
`params._meta` on each request. Use `server/discover`, `tools/list`
and `tools/call`. Results include `resultType` and the tool response
carries both structured data and a text rendition.

Clients using `2025-11-25`, `2025-06-18`, `2025-03-26` or `2024-11-05`
start with `initialize` and send `notifications/initialized`. Use one
protocol form per connection. Unsupported revisions return `-32022`
with the requested and supported versions. Each frame fits 2 MiB including
its newline. Use distinct string or integer request IDs. The server admits
one tool call at a time and honours `notifications/cancelled` for the
matching request. Each roster has at most 1,024 parts and 1,024 relationships,
with up to 4 KiB per supplied text field and 256 KiB of field data overall.

### Connect to external servers

Kuru detects the [protocol revision](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
on the admitted stdio or Streamable HTTP transport. It probes with
[`server/discover`](https://modelcontextprotocol.io/specification/2026-07-28/server/discover)
and reuses the answer on that connection. An older stdio server can reject
the probe, exit, or stay silent until the ordinary I/O inactivity limit. If
it exits, Kuru starts the same command once more and begins with the
handshake. Kuru
ignores one answer that arrives after that. On HTTP
any client error except 401 and 403 can select the handshake. Kuru checks
its body for a modern error before falling back. A server that answers the
probe but offers only handshake revisions gets the handshake too. If no
revision matches, the alias diagnostic lists the offered version dates.

- With `2026-07-28`, each request carries the protocol version, client identity
  and capabilities. No handshake, roots, sampling, session ID or DELETE is
  used. Cancellation closes an HTTP response or sends
  [a stdio cancellation](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
  for that request ID. A broken tool response has an unknown outcome. Check
  its effect before deciding whether to call it again. A new listing is safe.
- With `2025-11-25`, `2025-06-18`, `2025-03-26` or `2024-11-05`, the client
  sends `initialize` and `notifications/initialized`. HTTP retains the
  negotiated session ID and version headers and closes sessions when possible.

Both forms discover each advertised list and use `tools/call`. Stdio keeps
an independent native owner for the process tree, pipes and stderr drain.
The stateless [HTTP binding](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)
adds `MCP-Protocol-Version`, `Mcp-Method` and, for a tool, prompt or resource,
`Mcp-Name`. Tool schemas can mark a string, boolean or safe integer along a
chain of `properties` with `x-mcp-header`. Its value names a unique
`Mcp-Param-*` header. Missing fields omit the header. Unsafe or ambiguous
header values use the protocol's Base64 envelope. Generated values have
the same 16 KiB individual and 64 KiB parameter-group bounds as static
values. Invalid declarations omit the tool and produce a bounded diagnostic.

In `kuru tools` and `/tools`, an MCP entry carries a unique `name` and
an `mcp` object with `alias` and `original_name`. The terminal card shows
`alias/original_name`. Kuru records that pair from the offer on the private
tool use. The next model request keeps the unique name and omits the added
metadata. A cached identity alone cannot authorize a call. Older records,
unknown proposals and labels withheld by redaction may lack this field.

A matched JSON-RPC error ends that call. Its details stay private and
other tools remain available on the same session. Kuru never replays
the call because the server could have completed part of its work.
A permanent refusal to delete a session is reported once. A later
discovery can open a fresh session.

Each tool call supplies a
[`_meta.progressToken`](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/progress).
Increasing `notifications/progress` values for that request can update its
pending terminal card. The optional total is displayed when usable. Kuru
discards free-form messages and omits progress from results, history and model
requests. Stdio also drains notifications when idle. Handshake connections
answer `ping` and refuse `sampling/createMessage`.

An MCP [tool list change](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)
or the corresponding resource or prompt list change
sets a pending refresh for that alias. Kuru checks for changes before the
next provider request or parallel wave and refreshes each changed alias
once. A notice received during refresh waits for the following wave.
A session that expires during a call sets the same pending refresh, so the
next offer shows the tools of the new session.
Already proposed calls keep their original names and hook selection.

On 2026-07-28 Kuru opens a [subscription](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/subscriptions)
for the lists the server advertises with `listChanged`. Kuru accepts only
the acknowledged subset on that request's subscription ID. Stdio shares
the process reader and cancels by request ID. Streamable HTTP uses a
separate POST and closes its response to cancel. A broken stream can
reopen with a fresh ID after backoff. It carries no session or event cursor.
A completed subscription ends listening.

The earliest explicit [`ttlMs`](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/caching)
expiry across list pages also prompts a refresh at the next offer.
Zero or negative values mark the listing immediately stale. Kuru relies
on change notices and ordinary discovery when this hint is absent. These
hints cannot extend a permission or keep an old route alive.

On Streamable HTTP versions from March through November 2025, a server
advertising `tools.listChanged`, `resources.listChanged` or
`prompts.listChanged` also gets a separate listening GET with
the negotiated headers. This connection can remain quiet between calls.
Each event is bounded independently. After a disconnect Kuru reconnects
with its own last complete event ID when present, observes `retry` and
backs off repeated disconnects. HTTP 405 ends listening for this session.
So does a 401, 403 or 404 before the server has accepted a listening stream,
because listening is optional and the tools may still work. The next request
finds a session or login that is really lost. On a later reconnect the same
answers revoke the old routes, as a different session ID always does. Kuru
stops the listener before DELETE.
Listening alone never grants access to roots or other user data.

The client advertises [roots](https://modelcontextprotocol.io/specification/2025-11-25/client/roots)
on the four handshake revisions. A server may ask for `roots/list`
[while handling a client request](https://modelcontextprotocol.io/seps/2260-Require-Server-requests-to-be-associated-with-Client-requests).
The answer contains exactly the reviewed workspace as a file URI. It is
empty inside Kuru's private state or when Kuru cannot revalidate the directory.
Standalone requests receive no root. Kuru does not advertise root change
notifications. This disclosure neither grants local tool permissions nor
confines the server process.

Shutdown stops new MCP work and closes aliases concurrently. Waiting for an
alias or worker to accept closure can stall for 60 seconds. Once accepted,
Kuru follows the HTTP session close or native owner through settlement.
Normal [stdio shutdown](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle#shutdown)
starts by closing input. Kuru gives the peer 300 ms of inactivity to exit
before starting owned termination. Native cleanup reports a stall after
five seconds without progress toward tree absence. After confirmed exit,
one second of silence stops a remaining stderr drain. At most 8 KiB of new
diagnostic data can renew a close. If Kuru reports unconfirmed cleanup,
the independent worker retains the process until it can verify settlement.

For [handshake-based Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports),
an empty SSE event can prime the response. If the stream breaks or closes before
the answer, Kuru waits the server's `retry` interval in milliseconds, then sends
a GET to the same endpoint with the last complete event's `Last-Event-ID`,
authorization, static headers, session ID and negotiated version. Kuru never
redirects the request or repeats the original POST. A missing cursor, three
consecutive GETs without cursor progress, cancellation or the shared 2 MiB
response limit ends recovery. Resuming only reads the outstanding response.

HTTP 404 on a listing or call carrying a session ID retires that session. Kuru tries
one new initialization without the expired ID and restarts discovery at page
one. Only the complete, validated and filtered catalog restores routes. An
expired tool call, resource read or prompt request reports failure even when
renewal succeeds. Check the effect before deciding whether to try it again.

Each tool receives a stable namespaced identifier derived from the configured
server alias and original tool name. Its description retains both names. This
prevents collisions with built-ins and between servers. Each tool must
provide a valid input schema. Kuru detects 60 seconds of silence
on each HTTP read or stdio read, write or flush. HTTP connection setup has
its own 10-second stall limit. A call can last longer while it reports
progress, logs or sends the client requests. The 2 MiB
protocol limit still applies. At most 1,024 unrelated notifications and
server requests can arrive on stdio between advances of one request.
A call that repeats an old progress number stops once 60 seconds have
passed without an advance. Other messages do not count as a stall.
Pagination is bounded and repeated
cursors are rejected. Tool mutations are not retried automatically after
transport failure. Discovery validates and publishes each configured alias
separately, so one failed server does not hide
built-in tools or tools from healthy servers.

If a live server rejects a listing or supplies invalid pages, Kuru can keep
the previous complete tool catalog on that same stdio worker or HTTP session ID.
The alias stays live with a refresh diagnostic only while its reviewed
workspace, credential context and published routes still match. Partial
results never replace known tools. An ambiguous reply, lost session or
cancelled request disqualifies the old routes. Stale entries are for
inspection only until a complete live discovery succeeds. The status of a
stale or degraded alias names the cause when Kuru knows it, such as a scope
step-up, an HTTP status or a command that did not start. A failed listing
over HTTP is described without the endpoint or the server's own message.
Kuru retains at most 2 MiB of tool metadata per alias for this recovery.
A larger listing can still serve its fresh offer. When possible, Kuru keeps
only its names for stale inspection after a failure.
After an authority change the running process may also display prior names
alone. These names never enter model or hook offers. Only a complete stale
entry with matching authority can appear in an offer, marked unavailable.

The client also accepts servers that only advertise
[resources](https://modelcontextprotocol.io/specification/2025-11-25/server/resources)
or [prompts](https://modelcontextprotocol.io/specification/2025-11-25/server/prompts).
Each of `tools/list`, `resources/list` and `prompts/list` has its own cursor,
with at most 100 continuations and 10,000 entries per list. Resource and
prompt pages share a 2 MiB limit and prompts may describe at most 10,000
arguments in total. URI, prompt and argument identities must be unique in
their respective lists. A URI can name a user, as database addresses do. A
password or recognized secret in one invalidates the whole listing. After an
unsuccessful refresh, only tools can keep their previous live routes. Kuru
refetches older private catalogs. A private catalog holds up to 256 resources
and 256 prompts in a 512 KiB record. When a longer listing does not fit, only
the tools remain for stale inspection. Inspection does not issue
`resources/read` or `prompts/get` or subscribe to changes to an individual
resource. It never grants the server instruction authority.

With a live eligible resource, workspace-capable parts can use
`resource_list` and `resource_read`. Try the same calls directly on a
configured server named `reference`.

```sh
kuru tool resource_list --args '{"alias":"reference"}'
kuru tool resource_read --args '{"alias":"reference","uri":"docs:handbook"}'
```

The optional alias narrows the listing. Each page examines 32 entries,
omitting denied addresses. Pass a numeric `next_offset` back as `offset`
until it is null. The selected read requires an alias and exact URI.
An `mcp_resource` decision precedes opening the selected server for a direct
read. The connector sends `resources/read` to that server only. It never
opens a local file or contacts a web address named by the URI.

Prompt retrieval uses a distinct user path with the `mcp_prompt` selector.
`prompts/get` accepts only declared string arguments and requires each
mandatory argument. Returned user and assistant text becomes ordinary
untrusted data. Server roles cannot create instructions or tool grants.

Both operations require a fresh, matching live listing. Results identify
the alias and URI or original prompt name and mark the text untrusted.
Kuru redacts recognized secrets and refuses unsupported media, mismatched
URIs, empty text and bodies whose text or projected JSON exceeds 128 KiB.
When the server answers with an error, such as for a missing resource, Kuru
reports the refusal and keeps the session and its tools.
Cancellation and transport failures never replay a fetch.

In the local terminal, submit `/mcp prompt ALIAS NAME [JSON]` or include
`[[mcp:ALIAS:URI]]` in a draft. Use Enter on macOS or Linux and F9 on
Windows. The active driver holds its session through foreground review and
cleanup. Esc, a failed selection or an expanded message over 128 KiB stops
the submission and returns the draft to the composer. The local history keeps the original draft while the
admitted turn shows the attributed text. Server roles, shell prefixes and
commands inside the response confer no authority. References in Markdown
code, escaped markers, command expansions and relay submissions stay
literal. Kuru reads up to eight distinct resources per message.

### MCP questions

On handshake revisions the outbound client supports
[form elicitation](https://modelcontextprotocol.io/specification/2025-06-18/client/elicitation)
on the 2025-06-18 and 2025-11-25 revisions and
[URL elicitation](https://modelcontextprotocol.io/specification/2025-11-25/client/elicitation)
on 2025-11-25. It accepts `elicitation/create` only during the originating
`tools/call` on stdio or the HTTP response stream. It answers that server
request ID once. Waiting for a human pauses the inactivity check and leaves
call cancellation available.

On 2026-07-28, the client offers
[forms and links](https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation)
on eligible `tools/call`, `resources/read` and `prompts/get` requests.
An [input-required result](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr)
can ask several questions. Kuru checks the set before displaying any of it.
Once you confirm every answer, Kuru sends the original operation again
to that server with a new ID, the current answers and the exact opaque
`requestState` if supplied. It carries no state over to a later question.
A decline, dismissal, unsupported set or state-only result ends the request
without a continuation. The server stays connected and the outcome is not
uncertain. A broken response never triggers another send.

Only the original terminal can open a question during a local turn or
while preparing an explicitly selected prompt or resource for that turn.
No attached client, delegated reviewer, model, default value or approval
can provide an answer. Headless calls and lost respondents cancel a
handshaken question and send no stateless continuation. Kuru keeps private
answers and state out of model requests, transcripts and control events.
The remote server can still include that data in a result.

Review the displayed alias and fields. Tab moves to the next field and
Shift+Tab to the previous field. Ctrl+U clears the field. The page follows the
field being edited. PageDown and PageUp move through the rest. Once every page
has been on screen, F9 on the last page sends the displayed response or opens
the complete reviewed HTTPS URL through the desktop. Ctrl+D declines and Esc dismisses.
On handshake revisions these send `decline` and `cancel` respectively. No URL prefetch, browser automation or credential handoff occurs.

On 2025-11-25 a server can also refuse a tool call with error `-32042` and
list the links a person must open first. The server has not run the call.
Kuru offers those links in order under the same review and limits, keeps the
session and reports the call as failed. It never sends the call again itself.
Ask for the same work again after finishing in the browser. A run without a
person reports the refusal and opens nothing. One link that Kuru cannot show
withholds the whole list. For a resource or prompt the same error is an
ordinary refusal and offers no link.

Each call accepts up to eight requests, each with up to 16 KiB of parameters.
The message can use that whole size and have several lines. Names, titles,
descriptions and choices are single lines of up to 1 KiB. Kuru refuses a
request with other control characters, hidden text or a recognized secret.
Forms allow 16 flat fields of text, numeric, boolean or single or multiple
choice type. A blank optional field is omitted. Multiple choices use a JSON
string array. Field values are limited to 4 KiB each. String formats are
display hints. Nested objects, pattern constraints, recognized secret names
and unsafe targets are refused. Links are at most 2 KiB.

### MCP authorization

The client refuses sampling. For HTTP authorization,
Kuru applies the MCP 2026-07-28 authorization contract on both the
per-request and handshake revisions. It
validates protected-resource and authorization-server discovery, resource
binding, PKCE, state, RFC 9207 issuer responses, challenge-authoritative scopes,
configured/CIMD/DCR client registration and advertised device flow.

Browser login requires the callback state, code and issuer to validate within
ten minutes of the URL becoming ready. Connecting early or sending partial
data cannot extend authorization. Each read or write on an accepted
loopback connection can stall for five seconds. Device login counts the
issuer's lifetime from receipt of the grant, including time spent showing
the code. Kuru follows the [device polling interval](https://www.rfc-editor.org/rfc/rfc8628#section-3.5)
and adds five seconds on every `slow_down` response, even beyond a minute.
If the alias credential lock stays busy for 30 seconds, the waiting operation
reports contention and leaves the owner alone.

For `client_metadata_url`, the operator hosts a public HTTPS document at a
non-root path. It lists `client_name`, the exact configured URL as `client_id`
and `redirect_uris` including `http://127.0.0.1/oauth/callback`. The issuer must
accept Kuru's per-login loopback port. Kuru keeps that exact client ID through
login, refresh and revocation. If the issuer does not advertise
`client_id_metadata_document_supported`, login stops before authorization
without attempting dynamic registration.

Kuru stores its own alias-bound OAuth records only in the native secret store.
Each [local user](usage.md#choose-a-local-user) signs in separately for the same
project and alias. The default user keeps the original account namespace. A named user's
account also depends on the selected data directory. If you move it, sign in
again with that user. Signing out affects only the selected account.
On Windows, Credential Manager can lose changes that programs make at the same
moment. Kuru makes its own calls one at a time across all of your sessions, but
it cannot hold back other programs.

If you signed out on Windows before Kuru serialized those calls, a deleted
MCP login or parts of it may have reappeared. Run `kuru mcp logout ALIAS`
again with the same workspace and local user. An incomplete login is never
sent to a server. Kuru can remove the remaining pieces when the account
record still identifies their generation. If that record is gone, Kuru
cannot identify the pieces safely. Revoke the old grant at the provider
even if Kuru reports no local login.

Refresh rotates the stored generation before use. An invalid-token discovery may
refresh and retry discovery once; tool calls and ambiguous rotating refreshes are
never replayed. Static authorization headers and OAuth are mutually exclusive on
one alias. `mcp login|status|logout` and `/mcp login|status|logout` share the same
connector operations. Logout always deletes local state and reports remote
revocation independently.

### MCP account recovery

On macOS volumes that provide a UUID, sign in again after upgrading from
mount-specific accounts. Kuru never sends an older account's token to a
server. If the project still has its original mount number and private
lock file, `kuru mcp logout ALIAS` also removes that exact older record.
The result `legacy_local_only` means only an older local record was found.
If the volume has already been remounted or the private state has moved,
revoke the old grant with the provider. Kuru cannot reconstruct a past
mount number safely.

## A2A

Kuru supports A2A 1.0 JSON-RPC messages, streams and task operations.
It sends `messageId`, `contextId`, `ROLE_USER` and text parts, with the
`A2A-Version: 1.0` header. Protocol errors, malformed
responses, response-size excess and timeouts become observable call errors.
Outbound HTTP detects stalled setup after ten seconds and a stalled read
after 60 seconds. Each new response frame renews the read window.

After permission for the alias and message, Kuru fetches the public
[A2A 1.0](https://a2a-protocol.org/v1.0.0/specification/) card anonymously.
For endpoints ending in `/agents/ID`, it appends `/.well-known/agent-card.json`
to the full part path, including any gateway prefix. For other endpoints
it reads `/.well-known/agent-card.json` at the configured origin.
The card must offer JSON-RPC 1.0 at
the configured URL, text/plain input and output, and no required extensions.
Kuru never follows redirects or takes a different endpoint from a card.
It checks public access or an exact alternative of HTTP bearer and header API
keys before resolving any [header references](configuration.md#external-agents).
Missing, malformed and incompatible cards prevent message dispatch.
Failures after dispatch can leave the result unknown. Avoid resending work
until you know its outcome.

The mode's `work.workspace` policy also applies to configured A2A aliases.
With `every_part`, a part can ask an external peer during deliberation,
peer work or speaking. With `none`, the tool is unavailable. Each send
spends one call from the shared turn allowance. A permission denial blocks
every part before any request. Internal peer mail and dreams trigger no
implicit exchange.

The authenticated destination sees only the explicit message and the A2A
envelope. `ROLE_USER` denotes the sending client. A stable opaque context
binds the project, mode, session, acting part and alias. This starts fresh
conversations for peers that previously received raw session IDs. Tool
receipts stay with the acting part. Visibility and flow policies govern
any contribution or peer work result the part sends onward.

### Outbound streams and recovery

Kuru chooses `SendStreamingMessage` when the verified card offers streaming.
Other peers receive `SendMessage`. Only settled message, status and artifact
text reaches the acting part. The connector handles text fragments and
marks unsupported parts as omitted. Each SSE connection allows 64 MiB for
framing and event data. Kuru checks the task and context of each working
update and discards its payload without charging it to that allowance.
Individual JSON events, retained artifact content and the assembled text
result each have a 2 MiB limit. The read timeout measures silence, with no
total turn deadline.

After a broken stream, Kuru can use `SubscribeToTask` once and `GetTask` once.
This includes reaching the transport limit after a task is bound.
When the first acknowledgement was lost it can first use `ListTasks`
for this opaque context only. Recovery requires one complete page of at
most 100 tasks and exactly one match for the original message ID, role
and text. Each follow-up rechecks the workspace and stays on the approved
URL with its original headers. A dropped reply never causes another send.

Cancelling the local turn during a verified active task also requests
`CancelTask` once and awaits its response. Missing, ambiguous or conflicting
proof leaves the outcome unknown. Check the remote service before issuing
another request. A confirmed stop cannot undo earlier remote actions.

### Inbound conversations

For inbound messages, keep the returned `contextId` for follow-ups and retries.
Omitting it starts a new conversation on every send. Each conversation has
its own retained Kuru session in this project, independent of the startup
session. A busy driver, removed session, different mode or unproven binding
prevents admission. A previous release's unbound messages stay in their
original session. A session name alone cannot grant remote access.

The `messageId` is the durable turn ID inside that conversation. Repeating a
completed message with the same context, role, text and endpoint returns its
answer without another model or tool call, including after restart. Changed
reuse fails. Interrupted work is never replayed automatically. Check possible
external effects before asking again with a new message ID. IDs contain
1–256 bytes. Inbound JSON bodies are limited to 128 KiB. File and data parts
return the unsupported-content error. Push notification methods and extended
card requests return their respective A2A errors.

The caller's bearer grants access to this project's agent service. Share it
only with trusted callers. A2A actors cannot use cross-session conversation
summaries. The mode's permitted durable project notes and named stores remain
available. A part endpoint produces an ordinary targeted public question and
answer, inspectable through `kuru sessions export`. Local turns use their own
sessions.

An accepted turn runs until it finishes, fails or is cancelled. Disconnecting
while queued withdraws just that request. Disconnecting during a direct
request cancels its turn.

### Inbound tasks

The default `SendMessage` waits for a direct reply. To keep working after
disconnect, set `params.configuration.returnImmediately` to `true`. The reply
contains `result.task` only after the turn is durable. Keep its `id` and
`contextId`. Every admitted ingress turn can also be found through
`ListTasks`, including a direct turn whose reply was lost.

Use the original authenticated root or part endpoint for every operation.
The bearer authorizes the endpoint's inbound tasks across client contexts.
It grants no access to local turns. Supply the task address in `params.id` for
`GetTask` and `CancelTask`. The result is a task. A missing or inaccessible
address returns `-32001`. Cancellation of work that already settled or has
no proven live worker returns `-32002`. Sending another message to a task
returns `-32004`. Continue the context with a fresh message instead.

`ListTasks` returns `tasks`, `pageSize`, the matching `totalSize` and
`nextPageToken`. Pass the token back as `pageToken` with unchanged filters,
stopping at the empty string. Each response uses one committed revision,
ordered by status time descending and then stable address. Later pages can
reflect later work. The page size defaults to 50 and accepts 1–100. Filter by
`contextId`, `status` or the inclusive RFC 3339 `statusTimestampAfter`.
Set `includeArtifacts` to receive an empty array. Text is in messages.
Listings default to status only. `historyLength` requests at most the last
two public messages per turn, and zero omits history. A page may contain
fewer records or omit long histories to stay inside the 2 MiB wire budget.
Read a selected task for its result. An individually oversized task reply
drops history first. If its status message alone still cannot fit, the
response preserves the state and reports `metadata.kuru.outputOmitted`.
Use a local public transcript export for that answer.

A running turn reports `TASK_STATE_WORKING`. Only a committed answer yields
`TASK_STATE_COMPLETED` and its authoritative `status.message`. Cancellation
waits for settlement and reports `TASK_STATE_CANCELED`. Failed or unresolved
work reports `TASK_STATE_FAILED`. Read the status message for possible
unconfirmed external effects. Task reads survive restart and never redispatch
the turn. A fresh message in the same context can continue after an interrupted
turn once the listener verifies its session and records the interruption.
Check any external effects before submitting related work.

### Watching a turn

The root and part cards advertise streaming. Send `SendStreamingMessage`
with the same parameters as `SendMessage` and read `text/event-stream`.
Each SSE data event is a JSON-RPC reply with the original request ID.
First save the current `result.task`. If already terminal, it is the only
event. Otherwise watch `result.statusUpdate` for that task and context.

A working message marked `metadata.kuru.provisional` replaces the current
preview. Only the selected speaker's latest public text is eligible. A
preview can skip updates and keeps at most 8 KiB of UTF-8, with
`metadata.kuru.truncated` when its beginning was omitted. Ignore comment
keepalives. Use only the terminal status for the outcome and answer. The
same 2 MiB bounds and explicit output omission apply per event.

Disconnecting a stream leaves admitted work running. To reconnect, post
`SubscribeToTask` with `params.id` to the original authenticated endpoint.
It starts with the current task. For terminal or unresolved work the server
returns `-32004`. If a stream breaks or reports an evidence error, use
`GetTask` to check the retained outcome before trying another action.

### Stopping a listener

To stop `kuru serve`, send **SIGINT**, **SIGTERM** or **SIGHUP** on Unix.
On Windows use Ctrl+C or a process-group break. Kuru installs these handlers
before reporting that it is listening. The first signal closes the listener,
refuses incomplete or queued requests and lets accepted turns finish,
including tasks whose original HTTP response has already returned.
Send a second signal during that wait to cancel the remaining work and
close blocked response writes. Clients that missed the terminal status
can check `GetTask` after restart.
Both paths wait for settlement, cleanup and session release. There is no
elapsed shutdown deadline. An answer already committed remains authoritative.
Cancellation cannot undo an external action that may already have begun.

Internal actors use typed peer envelopes and Tokio mailboxes. They do not issue
loopback HTTP calls to each other. A2A at the external boundary preserves peer
message intent and provides a future federation path without imposing a tree of
owners on the pool. Push notification delivery, unattended polling
and automatic agent discovery remain outside this subset.

The inbound service is optional. For a loopback test, use the demo to
exercise the protocol without sending a live model request. Omit
`--provider demo` to use your configured provider.

```sh
# Supply KURU_A2A_TOKEN through your secret/environment manager.
kuru --provider demo serve
```

The default listener is `127.0.0.1:7437`. V1 requires a loopback bind and a bearer
token of at least 16 characters; `--token-env` selects the environment variable.
For remote exposure, put an authenticated HTTPS gateway in front and pass
`kuru serve --advertise-url https://agents.example.org/kuru/`. This sets
the public URL on the root and part cards. It leaves the bind address and
bearer requirement unchanged. Omit credentials, queries and fragments.
Forward the public origin's `/.well-known/agent-card.json` to the root
card. Route the advertised base and its `agents/ID` paths to the listener,
including the part cards. Allow anonymous card reads and authenticate RPCs.

Configure each outbound endpoint explicitly under `external_agents` using
the exact advertised URL. For another Kuru on this machine, use
`http://127.0.0.1:7437/` or its exact part endpoint. Use a literal loopback
IP for authenticated HTTP. Replace a local credential-injecting proxy with
an `external_agent_headers` reference to the complete Authorization field.
The listener's `KURU_A2A_TOKEN` contains only the token.
