# MCP servers

Kuru connects to MCP servers over stdio or Streamable HTTP. Configure a named server, then use `kuru tools` to discover its tools, resources and prompts.

Each entry keeps the unique `name` used for calls. Look for `mcp.alias` and
`mcp.original_name` to identify the server and its original tool. For example,
the terminal card for `repo/read` shows which server supplied `read` even if
another server offers it too. The private tool use keeps the pair from the
original offer. Kuru omits this extra metadata from model requests. Older
records and labels withheld by redaction can lack the pair.

## Serve a pool over stdio

Point the MCP client's executable at `kuru` with arguments
`["-C", "/absolute/path/to/project", "mcp", "serve"]`. The client owns
the child process. Kuru reads newline-delimited JSON-RPC from stdin,
writes only protocol messages to stdout and opens no port. Close stdin or
interrupt the server to stop it. Pending work drains before exit.

The read-only `pool_state` tool takes an empty object. It returns the
selected mode, active and archived parts (ID, name, role and active flag),
and each relationship's kind and member IDs. A new workspace returns the
mode's initial roster. The tool starts no session or model request. Private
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

## Configure a transport

Choose where to save your MCP server definitions. Review the command or remote endpoint before enabling a server.

<!-- @include: ./configuration.md#choose-file -->

For a local process, use a command and arguments.

```toml
[mcp.local_service]
command = "/absolute/path/to/mcp-server"
args = ["--stdio"]
allow_tools = ["read_*", "search"]
deny_tools = ["*_secret"]
```

For an HTTP service:

```toml
[mcp.remote_service]
url = "https://example.com/mcp"
header_env = { Authorization = "REMOTE_MCP_AUTH" }
```

For an OAuth-protected HTTP service:

```toml
[mcp.team_service]
url = "https://mcp.example.com/tools"

[mcp.team_service.oauth]
enabled = true
client_id = "kuru-native-client"
scopes = ["mcp.read", "mcp.write"]
```

Replace the command or URL with your server. Each entry must have exactly one transport. Stdio entries can supply an `env` table; keep credentials out of shared configuration. HTTP entries cannot contain process arguments or an `env` table. Their `header_env` table maps header names to environment-variable names. Kuru validates the names and resolved values, limits values to 16 KiB each and 64 KiB per server, rejects protocol-owned headers, and sends resolved headers on initialization, discovery, calls, and session close without putting values in configuration or status output.

Entries default to `enabled = true`. Setting `enabled = false` leaves the alias visible as disabled but performs no header resolution, process start, connection, or cache read. `allow_tools` and `deny_tools` match original server names with `*` and `?`; deny wins, and a nonempty allow list omits unmatched tools before Kuru creates routes or provider-facing names.

OAuth aliases require HTTPS. Configure `client_id` or `client_metadata_url`.
If you omit both, Kuru can register a native application through an advertised
dynamic-registration endpoint. Configured scopes set a ceiling.
The protected resource's Bearer challenge controls the initial scope,
and an `insufficient_scope` challenge can add only its advertised scope to the
prior grant. `Authorization` and `Proxy-Authorization` static header references
cannot be combined with OAuth. Other validated static headers go only to the
protected resource, never to authorization-server endpoints.

Sign in with `kuru mcp login ALIAS`, add `--no-browser` to print the URL without
opening a browser, or select `--device` when the server advertises device
authorization. The no-browser callback is loopback: the browser must run on the
same host as Kuru or forward the printed callback port to that host. Inspect
redacted state with `kuru mcp status ALIAS` and sign out with
`kuru mcp logout ALIAS`. The TUI provides the same `/mcp login`, `/mcp status`,
and `/mcp logout` family.

Aliases namespace tool identifiers. The discovered description retains the original server and tool names. Call the identifier returned by `kuru tools` rather than guessing it.

## Client metadata

Set `client_metadata_url = "https://client.example.com/kuru.json"` in the OAuth
table and omit `client_id` and `client_secret_env`. Use an HTTPS URL with a
non-root path, up to 2048 bytes. You supply and host the public JSON document.
Its `client_id` must match the configured URL exactly, including any explicit
port. A browser client document can look like this.

```json
{
  "client_id": "https://client.example.com/kuru.json",
  "client_name": "Kuru",
  "redirect_uris": ["http://127.0.0.1/oauth/callback"],
  "token_endpoint_auth_method": "none"
}
```

Kuru picks a free loopback port for each browser login. The authorization
server must allow this [variable port](https://www.rfc-editor.org/rfc/rfc8252#section-7.3)
on the listed callback. If it does not advertise
`client_id_metadata_document_supported`, Kuru stops before browser or device
authorization, even if dynamic registration is available. Kuru keeps the same
client ID for token exchange, refresh and logout.

## Supported operations

Kuru detects the revision automatically on both transports, beginning with
[`server/discover`](https://modelcontextprotocol.io/specification/2026-07-28/server/discover).
It discovers the advertised tools, resources and prompts. Each tool needs
a valid input schema. Kuru uses `tools/call` to run it.

Run `kuru tools` or `/tools` to inspect the catalog. Under each alias in
`mcp`, look for `resources` with a name and URI, and `prompts` with
names and any argument descriptions and required flags. Empty lists are
omitted. Inspection never reads resource bodies or runs prompts. Listing
text comes from the server and carries no instruction authority.

On `2026-07-28`, each request carries the version, Kuru's identity and
capabilities. There is no handshake or session. Kuru sends the
[required HTTP headers](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)
including `Mcp-Param-*` for supported tool parameters marked with
`x-mcp-header`. Header names must be unique, including across nested
properties. An invalid declaration leaves that tool out of the catalog
and names it in the alias diagnostic. Other tools remain available.

Servers using `2025-11-25`, `2025-06-18`, `2025-03-26` or `2024-11-05`
receive `initialize` and `notifications/initialized`. A silent older stdio
server can take one inactivity interval to identify. When no version is
compatible, check the alias diagnostic for the versions it offers.

HTTP sessions preserve the negotiated session ID and version headers and close when possible. Each stdio subprocess has an independent native owner which drains stderr and retains the child tree and pipes through bounded cleanup.

Shutdown stops new work and closes aliases concurrently. For stdio, Kuru
closes input first and watches for exit. A shrinking process tree or a bounded
amount of new stderr data can extend the wait. If Kuru cannot confirm cleanup,
the owner keeps the process handles and continues checking until the tree
has settled. Check the effect of an interrupted call before retrying it.

HTTP authorization follows the [MCP 2026-07-28 authorization
contract](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization)
on both the stateless and handshake revisions. Kuru validates protected-resource and
authorization-server discovery, exact resource binding, PKCE S256, state, and
the [RFC 9207](https://www.rfc-editor.org/rfc/rfc9207) issuer parameter before
redeeming a code. Advertised [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628)
device flow honors server pacing, expiry, denial, and cancellation. The
device grant lifetime starts when Kuru receives it. Each `slow_down` adds
five seconds to subsequent polling intervals, even past one minute.

Browser login requires a validated callback within ten minutes of the URL
becoming ready. A partial or invalid callback cannot extend the lifetime of
the state. Loopback reads and writes each have a five-second idle limit.

Credentials live only in Kuru's native operating-system secret store. Kuru does
not read another harness's credentials and has no plaintext or session-only
fallback. Refresh rotates the native generation before a bearer token is used;
an ambiguous rotating refresh is not replayed. An invalid-token discovery
request can refresh once and repeat only discovery. Kuru never replays a tool
call after an authorization or transport failure.

Discovery validates each configured alias as a complete unit. If the server rejects a refresh or returns invalid pages, a live alias can show a warning and keep its previous tools. This requires the same stdio worker or HTTP session ID, the same workspace and credentials, and the exact published routes. Partial listings never replace previous tools.

When those checks fail, the old routes stop working. Kuru retains up to 2 MiB of tool metadata per alias for recovery. Larger tool catalogs work on fresh discovery and can fall back to names only for stale inspection. Resource and prompt metadata share a separate 2 MiB limit across all pages and require fresh discovery after a failure. The running session or a valid private cache can preserve a stale listing. The cache keeps only the tools of a server that lists more than 256 resources or 256 prompts, or whose record would exceed 512 KiB. A stale entry grants no permission and cannot be called. A server without a usable listing appears degraded. The status names a known cause, such as refused authorization, an HTTP error or a command that did not start. Run `/tools` for a new discovery. Built-in tools and healthy aliases remain available.

## HTTP recovery

On `2026-07-28`, cancelling a request closes the HTTP response. On stdio,
Kuru sends `notifications/cancelled` with the matching request ID.
An interrupted stateless tool call has an unknown outcome. Check whether
it took effect before trying again. Kuru can request a fresh listing.

On handshake revisions, an empty server-sent event can prime a response. If the stream closes early
with a cursor, Kuru waits the server's `retry` interval and resumes by GET at
the same endpoint. Kuru supplies `Last-Event-ID` alongside the authorization,
static, session and protocol headers. Leave that cursor header out of
`header_env`. Resuming keeps the original response size limit, follows no
redirects and stops on cancellation or after three consecutive GETs without
cursor progress.

When a server returns HTTP 404 for a session-bound request, Kuru tries one
fresh session and rebuilds the filtered catalog from page one. An expired tool
call, resource read or prompt request reports failure and is never sent again
automatically. Check whether the operation took effect before trying again. Later calls can use the new session
once discovery succeeds.

## Workspace root

On the four handshake revisions, a trusted server handling a request
can ask for the opened workspace with `roots/list`. Kuru checks the reviewed
directory again and shares just its file URI. Inside Kuru's private data
directory, or if that check fails, the list is empty. An idle server cannot
request this information. The root does not grant local tool permissions or
restrict a server process.

## Tool progress

Kuru asks for progress on each tool call. A server can report increasing
numbers with an optional total. Watch the pending tool card for updates such
as `Pending 7/12`. Kuru skips intermediate values when the terminal is busy
and discards free-form status text. The progress preview stays out of the
result, model input and saved conversation.

The stdio reader handles notifications between calls too. Both transports
answer pings and reject requests to sample a model.

## Requests for input

During a tool call a server can ask you to fill out a form or open a link.
Check the server alias and the question before answering. Keep passwords,
API keys and payment information out of forms.

- Type the value for the highlighted field. Use Tab and Shift+Tab to change
  fields, Ctrl+U to clear one and PageDown or PageUp to read longer forms.
  A longer form shows the page of the field you edit.
  A star marks a required field. Leave optional fields blank to omit them.
  For multiple choices use a JSON list such as `["red", "blue"]`.
- F9 sends the answer from the last page, once every page has been on screen.
  For a link, review the host and full
  address first. F9 opens it in your desktop browser. Kuru does not
  preview the site or read what you enter there.
- Ctrl+D declines the request. Esc dismisses it. Ctrl+C stops the turn.

A server can also refuse a tool until you open a link, for example to connect
an account. The call has not run. Open the link, finish in the browser, then
ask for the same work again. Kuru never repeats the call for you.

Only the original terminal can answer. Headless runs and turns submitted
through an attachment supply no answers. Permission to use a tool stays
separate from each response. Kuru leaves your reply out of chat and model
input. The server can still include it in a later result.

Servers using 2026-07-28 can also ask questions when you select a prompt
or read a resource. Kuru sends the same operation with your answers and
the server's state only after you confirm every question in a set.
Declining or dismissing sends no answers. An incomplete selection starts
no turn. If the response breaks after you confirm, check the outcome
before trying again.

Forms require protocol 2025-06-18 or later. Links require 2025-11-25
or later and an HTTPS address. Kuru accepts up to eight questions per operation,
16 KiB per request, 16 fields per form, 4 KiB per answer field and 2 KiB per
link. A message can have several lines. Kuru refuses a request that contains
hidden characters or a recognized secret.

## Read a resource

Use the alias and exact URI from a live listing. For an example server
named `reference`, the commands look like this.

```sh
kuru tool resource_list --args '{"alias":"reference"}'
kuru tool resource_read --args '{"alias":"reference","uri":"docs:handbook"}'
```

`resource_list` examines 32 entries at a time. Omit `alias` to list across
servers. When `next_offset` is a number, pass it as `offset` with the same
filter. A page can be empty if all its addresses are denied. The listing
does not fetch any resource.

`resource_read` checks the [resource rule](./configuration#tool-permissions)
before contacting the selected server. If the rule requires approval,
a direct command without a saved grant reports that permission is required.
A denied read never reaches the server. Kuru sends the URI to that server.
It never opens the URI itself.

The result contains `alias`, `uri`, `text` and `untrusted: true`. Kuru
redacts recognized secrets and refuses binary content, mismatched addresses
and projected results over 128 KiB. If the server answers with an error,
the read fails and the server's tools and other resources stay available.
A workspace-capable part gets these
tools only when a live server lists a resource it can request. A part
cannot run server prompts.

## Bring server text into a conversation

Run `/tools` to find the alias, resource URI, prompt name and required
arguments. Submit either of these drafts while the terminal is idle.

```text
Summarize the release process in [[mcp:reference:docs:handbook]].
/mcp prompt reference explain-policy {"chapter":"releases"}
```

Press Enter on macOS or Linux. On Windows use F9 so a pasted return can
only add a line. Esc cancels a pending fetch. An unapproved, interrupted
or oversized selection starts no turn and puts your draft back to edit.

- Resource references use exact listed URIs. Kuru reads each distinct
  reference once, up to eight in one message. Put examples in Markdown code
  spans or fences, or write `\[[mcp:reference:docs:handbook]]` to leave a
  marker literal.
- For a prompt name with spaces use JSON quotes, such as
  `/mcp prompt reference "explain policy"`. Omit the JSON object when no
  arguments are needed. Give each declared argument a string value.

The whole submitted message, including selected text, must fit in 128 KiB.
Kuru shows the alias and filtered content as untrusted user text. Embedded
commands, shell prefixes, file mentions and further references do nothing.
Attached clients submit ordinary messages and cannot trigger this fetch.
The local history retains your original draft, including addresses and
arguments. Keep secrets out of those fields.

## Catalog changes

When a server reports a tool, resource or prompt list change, Kuru refreshes that alias before the next model request. It finishes calls in the current batch under their original names and hook rules. Multiple notices can share a refresh. Existing filters and permissions still apply.

On 2026-07-28 Kuru [subscribes](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/subscriptions) to advertised list changes over stdio or a separate HTTP POST. Only changes acknowledged for that subscription count. A broken HTTP stream can reopen with a fresh subscription ID. Kuru also refreshes when the earliest explicit [`ttlMs`](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/caching) on any list page expires. The refresh waits for the next offer, so idle sessions do no periodic listing work.

Streamable HTTP servers advertising list changes can receive a separate listening GET on the 2025 versions. The stream can stay quiet. Kuru uses its own event cursor and backs off repeated disconnects. A 405 response disables listening on that session. So does a 401, 403 or 404 before the server has accepted a listening stream. The tools keep working without change notices. A lost session stops the old tools from working until live discovery succeeds.

## Bounds and permissions

A call can run longer than 60 seconds while its response progresses or the
server keeps logging. Progress reports are optional. Kuru
stops after 60 seconds of silence on an HTTP read or a stdio read, write, or
flush. HTTP connection setup has a ten-second stall limit. Protocol messages
remain limited to 2 MiB. A stdio request can receive up to 1,024 unrelated
notifications and server requests between advances. Repeating an old number
cannot keep a stalled call alive. Pagination is bounded and repeated
cursors fail. Transport failures and ambiguous cancellation do not automatically
retry mutations. An MCP application-error response does not disable an
otherwise healthy server.

For direct commands, an unavailable stdio server can include a recent bounded stderr tail on stderr. Kuru replaces its documented finite set of recognizable secret patterns before retention, then escapes terminal controls. This can miss encoded, transformed, new, or deliberately disguised secrets, and ordinary server-authored paths, URLs, or configuration-like text can remain. Runtime events, model input, and memory receive only fixed unavailable metadata, not the captured tail.

Enabling a server grants access to its tools. Its own permissions are independent of Kuru's built-in `allow_write` and `allow_shell` switches, though a [`[[permissions]]` rule](./configuration#tool-permissions) can additionally `allow`, `ask`, or `deny` a specific `{ kind = "mcp", alias, tool }` selector — MCP tool arguments have no pattern matching.

`kuru tools` and `/tools` report the same filtered metadata and one state per alias: disabled, live, stale, or degraded. Neither command makes a provider request.

## Current scope

The outbound client supports text resources. It does not subscribe to individual
resources, support sampling or periodically reload
configuration. MCP OAuth credentials are
separate from ChatGPT browser credentials and `OPENAI_API_KEY`. Logout always
deletes the selected local MCP credential. It reports advertised remote
revocation separately as revoked, refused, unavailable, or uncertain; local
deletion does not prove that the remote grant was revoked. See
[configuration](./configuration#mcp-and-external-agents) for layering and
server-count limits.
