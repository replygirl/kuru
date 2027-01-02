# A2A peers

Kuru uses A2A 1.0 JSON-RPC to communicate with configured external agents. Its listener supports direct replies, task monitoring and streaming. Internal parts communicate through typed envelopes and mailboxes.

## Configure an external peer

Choose where to save the connection.

<!-- @include: ./configuration.md#choose-file -->

```toml
[external_agents]
research_peer = "http://127.0.0.1:7437/"

[external_agent_headers.research_peer]
Authorization = "KURU_RESEARCH_HEADER"
```

This connects to a second Kuru on the same machine. To address one part, use
its exact endpoint, for example `http://127.0.0.1:7437/agents/ego` in Freudian
mode. Set `KURU_RESEARCH_HEADER` through your secret manager to the complete
`Bearer <token>` field value. Omit the header table for a public peer.
Use HTTPS outside loopback and keep credentials out of URLs and configuration.

Permission for `a2a_send` comes before any network access. Kuru first reads
the public [A2A 1.0](https://a2a-protocol.org/v1.0.0/specification/) card
without credentials. It checks the configured endpoint, JSON-RPC version,
plain text support and authentication before resolving header values.
Kuru supports HTTP bearer and header API keys. Its configured headers must
match a security option on the card. An incompatible card or redirect stops
the exchange. Kuru never sends credentials to an endpoint chosen by a card.

Kuru uses `SendStreamingMessage` when the peer advertises streaming and
`SendMessage` otherwise. Only settled text reaches the sending part.
Unsupported parts get an omission notice. Each connection allows 64 MiB for
framing and event data. Kuru checks the task and context of each working
update and discards its payload without charging it to that allowance.
JSON events, retained artifacts and final output each have a 2 MiB limit.
The connector detects a stalled connection after 10 seconds or a read
gap of 60 seconds. A progressing stream has no total time limit.

If the stream drops or reaches the transport limit after identifying the
task, Kuru can resubscribe once and read the task once without repeating
the send. If the address was lost, Kuru checks a single
page of up to 100 tasks in the original context. The page must be complete
and exactly one task must match the message. Cancelling a turn can also
stop an identified active task. Check with the remote agent before trying
again if the outcome is unknown.

## Which part sends a message

A part with workspace tool access can use `a2a_send` while deliberating,
doing work for another part or speaking. Each call spends the shared turn
budget. To restrict a destination, set a [permission rule](./configuration)
for its alias. Disabling workspace tools in a mode also withholds this tool.

Only the text the part chooses to send accompanies the protocol fields.
Each part has its own opaque conversation ID for each alias in a project,
session and mode. A reply goes to the requesting part's private history.
The mode's sharing rules govern what that part can contribute to other parts.

## Start local ingress

Supply a bearer token of at least 16 characters through `KURU_A2A_TOKEN`.
The listener expects only the token, without the sender's `Bearer ` prefix.
Start the service in the receiving project. These two loopback tests use the deterministic demo so checking the connection makes no live model request. Omit `--provider demo` to use your configured provider.

```sh
kuru --provider demo serve
```

The default listener is `127.0.0.1:7437`. `--bind` selects another loopback address and `--token-env` selects another environment variable:

```sh
kuru --provider demo serve --bind 127.0.0.1:7438 --token-env MY_A2A_TOKEN
```

For remote access, put an authenticated HTTPS gateway in front of the
loopback listener. Publish its exact base URL on both agent cards.

```sh
kuru serve --advertise-url https://agents.example.org/kuru/
```

This leaves the listener on loopback. Omit credentials, queries and fragments.
Forward `/.well-known/agent-card.json` at the public origin to the root card
and route `/kuru/` and its part paths to the listener. Allow anonymous card
reads, including `/kuru/agents/ID/.well-known/agent-card.json`. Keep RPCs
authenticated. Configure the sender with the exact advertised URL.

For a local peer, use a literal loopback IP for authenticated HTTP. Replace
a local credential-injecting gateway with the `external_agent_headers`
reference shown above.

## Message behavior

Requests use `messageId`, `contextId`, `ROLE_USER`, and text parts, with the `A2A-Version: 1.0` header. Responses may contain a message or a task. Terminal task text is extracted from status messages and artifacts.

Save the returned `contextId` and include it with every follow-up or retry.
Omitting it always starts a fresh conversation. Each context has its own Kuru
session in this project. One listener at a time can drive that session.
A local session with a similar name never becomes a remote conversation.

Within one context, a `messageId` identifies one turn. Both IDs take 1–256
bytes. Retrying a completed message with the same role, text and endpoint
returns the stored answer even after restart. Changed reuse fails. Check
external effects before using a new message ID after an interruption.
Another conversation may use the same message ID independently.

Limit the JSON body to 128 KiB. Send plain text only. Ingress refuses file
and data parts. The listener withholds summaries of other conversations.
The mode can still allow durable project notes and named stores. Treat
everyone holding the bearer token as trusted with the project and use
[`kuru sessions export`](./commands) to inspect a conversation's public turns.

Inbound turns have no total time limit. Keep the connection open for a
direct answer. Disconnecting withdraws a queued request or cancels its
active direct turn. Kuru finishes
cleanup before starting another turn. A stored answer remains available if
completion won the race with cancellation. An external action may already
have begun.

Protocol errors, malformed responses, excessive payloads, and timeouts become visible call errors.
Outbound HTTP stops after ten seconds of stalled connection setup or
60 seconds without a response read. Each new response frame renews the
read window.

## Track a task

Set `params.configuration.returnImmediately` to `true` on `SendMessage` if the
work should continue after you disconnect. Save `result.task.id` and
`result.task.contextId`. Use the same authenticated root or part URL for all
[A2A 1.0](https://a2a-protocol.org/v1.0.0/specification/) task calls.

| Method       | Parameters and result                                                                                              |
| ------------ | ------------------------------------------------------------------------------------------------------------------ |
| `GetTask`    | Pass `id` to read the task, including its final `status.message` when complete.                                    |
| `ListTasks`  | Find inbound turns, newest first. Filter by `contextId`, `status` or an inclusive RFC 3339 `statusTimestampAfter`. |
| `CancelTask` | Pass `id` to stop a running task on its listener. The reply waits for settlement.                                  |

Ask for 1–100 tasks with `pageSize` (default 50). Return `nextPageToken`
as `pageToken` with the same filters until the token is empty. Lists omit
history by default. `historyLength` selects up to two public messages per
task. Use zero to omit history. Large replies can shorten the page or omit
long histories to fit the 2 MiB response limit. If `GetTask` reports
`metadata.kuru.outputOmitted`, ask the operator to export the public
transcript for the full answer. Kuru uses text messages.
Setting `includeArtifacts` returns an empty array.

Tasks survive restart. An interrupted or unresolved turn reports failure
or cancellation. Read its status before retrying because external work may
already have started. An unavailable task returns `-32001`. If cancellation
returns `-32002`, read the task to check whether completion won the race.
To continue after a restart, reuse the context with a new message ID.
The listener checks the session and settles any proven interrupted turn
before admitting the new message.

## Watch a reply

Both cards advertise streaming. Use `SendStreamingMessage` with the same
parameters as `SendMessage`. Read each server-sent data event as a JSON-RPC
reply. First save `result.task.id`. A task that finishes immediately may be
the only event.

Watch `result.statusUpdate.status` for later changes. A message marked
`metadata.kuru.provisional` replaces the previous preview. It holds up to
8 KiB of public text. The `truncated` flag means earlier text was omitted.
Use the terminal status for the final answer.

Closing a stream leaves admitted work running. Reconnect to the same
authenticated URL with `SubscribeToTask` and `params.id`. You get the
current task first. If the task has settled, a subscription returns
`-32004`. Use `GetTask` to read the outcome after any interruption.

## Stop local ingress

On Unix, send SIGINT, SIGTERM or SIGHUP. On Windows, use Ctrl+C or a
process-group break. Kuru installs the handlers before announcing readiness.

The first signal closes the listener and refuses queued or unfinished
requests. Accepted turns and detached tasks can finish. Send a
second signal to cancel that work and close blocked response streams.
If a reply cuts off, check `GetTask` after restart. Both paths wait for
cleanup and session release, with no elapsed shutdown deadline.

## Current scope

Push notifications, unattended polling and automatic agent discovery are outside this subset. Configuring an endpoint keeps the local permission rules and private part memories separate.

See [parts and memory](/concepts/memory) for the boundaries within the local pool.
