# Providers & models {#authentication-models}

[Get started](./first-conversation) walks through a complete first conversation. For a quick connection check, choose a provider below.

<!-- @include: ./first-conversation.md#quick-provider -->

To launch an interactive chat after setup, run the matching command in your project.

<!-- @include: ./first-conversation.md#quick-launch -->

## Provider names

Use `--provider NAME` to choose a built-in provider or a
[named connection](/reference/configuration#named-providers). Kuru manages
the parts, memory and tool permissions for every provider.

| Provider    | Authentication                     | Use                                             |
| ----------- | ---------------------------------- | ----------------------------------------------- |
| `codex`     | ChatGPT browser or device sign-in  | Direct ChatGPT subscription requests by default |
| `responses` | API key in an environment variable | Direct OpenAI Responses API access              |
| `anthropic` | API key in an environment variable | Anthropic Messages with a model you select      |
| `demo`      | None                               | Deterministic offline exploration               |

For a [Chat Completions server](#use-a-chat-completions-server), create a
named connection. You can omit the key if the server allows it.

## Sign in with ChatGPT

Kuru handles sign-in and sends model requests directly to OpenAI. Install Kuru,
then sign in with your ChatGPT account; no Codex CLI, Node or npm installation
is required.

`kuru login` opens your browser and waits for the local authorization callback.
To open the printed URL yourself, use:

```sh
kuru login --no-browser
```

Browser login uses the local callback port `1455`. If that port is occupied,
Kuru reports the conflict; use device authorization instead. If launching the
browser fails, the printed URL remains available for manual sign-in.

For device authorization:

```sh
kuru login --device
```

Kuru waits up to ten minutes for a valid browser callback. Device codes follow
the issuer's expiry, with a ten-minute fallback. If you authorize in time,
the token exchange can finish while it continues to receive data. Press
Ctrl+C to cancel a pending login.

After either sign-in flow succeeds, Kuru lists the available subscription model
IDs. If that listing fails, sign-in remains successful; retry with
`kuru --provider codex models`. Listing models sends no inference request.

### Where your sign-in is kept

Kuru keeps ChatGPT tokens in macOS Keychain, Windows Credential Manager or
the desktop Secret Service on Linux. If the host has no such service, Kuru
uses its private credential file. Sign-in confirmation, `/auth` and
`kuru doctor` identify the location. The `credential_location` field in
`kuru auth` and the doctor's subscription check uses `native` or
`private_file` when a location has been selected.

On a headless Linux host without a session bus, a new sign-in can use the
private file. If `DBUS_SESSION_BUS_ADDRESS` is set but Kuru cannot connect,
restore the session bus and try again. A sign-in already in Secret Service
stays there even when the bus is missing.

Keep using the same [local user](../concepts/data-privacy#local-user-profiles)
and `--data-dir` or `KURU_DATA_DIR` for login and chat.
The private `auth/openai` directory holds a binding for a native sign-in.
Copying that directory to another machine does not transfer the account.
Run `kuru login` there to sign in again. The same command recovers a sign-in
whose native item was deleted, for example by a keychain reset.
For an older file sign-in, the first ordinary subscription operation moves
it to the native store on a capable host. Kuru checks the complete stored
record before replacing the file with the binding. Retry the operation
after an interruption. To make the move before chatting, run
`kuru --provider codex models`. A local status check alone leaves storage unchanged.
Signing out before the move clears the file directly and does not need the
native store.

If the service is locked, unlock it in your desktop session. If access is
denied, check that the current Kuru executable is allowed to use the service,
including after an update. macOS can report a changed executable as locked, so
check this too if the keychain is already unlocked. When it is unavailable, restore the original
service and retry. Kuru never moves a native sign-in back into a file.
The interactive terminal still opens with the reason in its first notice, so
you can read history and use `/auth`. Restart Kuru after restoring access.
Older file backups may still contain tokens. Other processes running as
you, including approved shell commands, may be able to ask the operating
system for your credentials. Kuru never imports other applications' logins.

`kuru auth` prints local status as JSON without creating credentials or
opening project memory. It omits tokens and keys but can include your
account ID and session expiry. Keep the output private. To check an API
connection, run `kuru --provider NAME auth`. It checks local key availability
using the first configured variable in a key pool. A missing or blank
value yields `"api_key_available": false`. If the variable contains invalid
Unicode, the command reports a text error without printing its contents.
The [doctor](./troubleshooting#sign-in-and-models) reports a missing or
unusable key as `route_key_absent`. To check
catalog access, use [`kuru --provider NAME doctor --online`](./troubleshooting#online-checks).

### Check subscription access

`kuru canary --model MODEL_ID` is an optional, bounded check of the fixed
ChatGPT subscription route. It checks local credentials, the subscription
catalog, and one no-tool completion for the explicitly selected model. Its JSON
report distinguishes verified, incompatible, and inconclusive observations;
each stage it did not reach remains unobserved. It does not use the Responses
API key route or activate project tools or memory. No live canary is required
for ordinary use, CI, or release.

## Sign in inside the terminal

Open `kuru` even if you have not signed in yet. Use `/login` for browser
sign-in, `/login --no-browser` to open the URL yourself, or
`/login --device` for a device code. Press Esc to cancel pending sign-in.
Keep the displayed link and code private.

If Kuru holds a draft because you are signed out, type `/login` directly
after the notice. Your text comes back so you can press Enter to send it.
Additional messages submitted during login wait in order and return to
the draft if sign-in fails, you cancel or the account changes. A successful
login on `codex` refreshes the model and effort pickers. If discovery
fails, retry with `/model` while signed in. Signing in from a session on
another provider leaves that provider selected.

`/auth` shows the local account, expiry, authentication and API-key
availability, even during a turn. Wait until work settles to sign in or
sign out. Kuru keeps these details out of session exports and memory.
In [plain mode](../reference/commands#accessibility), sign-in links,
device codes and account details can remain in terminal scrollback.

### Review a destination

Kuru can remember the first destination when you start a new, empty
project. It asks before sending existing project memory or conversations
to a new recipient. This decision is separate from workspace trust.

- **When starting an API session**, check the project, provider name,
  protocol, origin and endpoint fingerprint. Type `1` and press Enter to
  share. Enter alone cancels.
- **In chat**, check the ChatGPT account or the destination shown for a
  part. With the default keys, press Right to select Yes and Enter to
  confirm. Esc declines. In plain mode, choose **Select Yes for review**
  and then **Confirm sharing**, or choose **Decline**. Type the number
  shown for each choice and press Enter. Use `/auth` to revisit a pending
  ChatGPT account decision.

The decision covers new and resumed sessions in that project. The private
record stays outside memory backups. A restored project or an older store
without such a record requires review. Login and model discovery do not
send project content.

If a script receives `chatgpt_destination_unconfirmed` or
`provider_destination_unconfirmed`, open `kuru` in the same project with the
same [local user](../concepts/data-privacy#local-user-profiles), data
directory and provider settings. A part's assigned provider or fallback can
ask for review when that part needs it. A script cannot approve a change.
Check the session for completed work before retrying.

### Can a request go to another provider?

Check `/model @` for [assignments by part](../reference/configuration#assign-a-provider-to-a-part).
One part can use a different service from the session default. You can
also configure [ordered API keys](../reference/configuration#ordered-api-keys)
for one service or a [fallback provider](../reference/configuration#choose-a-fallback-provider).

If a service rejects a request because of a rate limit or temporary
outage, Kuru can try the next configured key or provider after retries.
Each new destination needs its own sharing decision. A sign-in failure,
an interrupted stream or an uncertain outcome stops the request.
Use `/cost` to see which providers took part.

## Sign out

Use `/logout` in the terminal or run `kuru logout` with the same data
directory you used to sign in. Sign-out needs no confirmation and affects
other running Kuru processes that share that directory. Kuru waits
for any refresh in progress, then sends the stored refresh token and client ID
once to `https://auth.openai.com/oauth/revoke`. This endpoint shares the
[subscription compatibility](#subscription-compatibility) limits below.
Kuru clears its local session even if you are offline or press Ctrl-C during
the network wait. If local sign-out fails, correct the reported storage problem
and run `kuru logout` again.

Read the remote result separately. An acknowledgement means the issuer
accepted the request. It can also acknowledge an unrecognized token. Already
issued access tokens may keep working. A refusal or an unknown outcome means
revocation is unconfirmed. An interrupted refresh can leave the latest token
unknown even if the issuer acknowledged the previous one. Once the local
grant is gone, another logout has nothing to send.

Environment API keys, MCP credentials and other applications' stores stay
unchanged. Use `kuru login` when you want to sign back in.

## Subscription compatibility

`codex` is Kuru's native compatibility route for a ChatGPT subscription. It
uses client `app_EMoamEEZ73f0CkXaXp7hrann`, issuer `https://auth.openai.com`,
the fixed subscription base `https://chatgpt.com/backend-api/codex`, and catalog
compatibility version `0.154.0`. Browser OAuth uses `/oauth/authorize` and
`/oauth/token`; device authorization uses the issuer's `/api/accounts/deviceauth`
paths. These are fixed connector values, not configuration options or a public
OpenAI contract for Kuru, so availability can change or stop working.

`responses` and named Responses connections use `api_base` and `api_key_env`.
Kuru never sends a ChatGPT session to a configurable endpoint.

When this compatibility contract changes, update the connector literals and
their independent loopback assertions together: `auth/tests.rs` covers browser
and device OAuth paths, and `providers/subscription_tests.rs` covers the fixed
subscription base and catalog version. Run `kuru auth` and `kuru models` to
inspect local status and the current catalog; a user-participating live check is
separate from these deterministic tests.

For existing configurations, remove `codex_command`; it no longer selects an
external executable. Keep `provider = "codex"` and run `kuru login` to establish
Kuru's own session.

## Discover models and effort

<ExampleSwitch kind="provider">

<template v-slot:codex>

Use your ChatGPT subscription to list available models and effort levels.

```sh
kuru --provider codex models
```

</template>

<template v-slot:responses>

With `OPENAI_API_KEY` available, list the models on your API account. Choose a chat model explicitly.

```sh
kuru --provider responses models
```

</template>

<template v-slot:anthropic>

With `ANTHROPIC_API_KEY` available, list the models your account can use. Choose one explicitly.

```sh
kuru --provider anthropic models
```

</template>

<template v-slot:compatible>

Use the name of the [connection you configured](#use-a-chat-completions-server). If the server has no model list, use the exact ID from the server.

```sh
kuru --provider local models
```

</template>

</ExampleSwitch>

Run `kuru --provider NAME models` to see the model IDs and reasoning
efforts the selected provider advertises for your account.
This checks only that provider. The demo catalog is local.
A Chat Completions server can work without a listing if you give a model
ID. Use exact IDs such as `gpt-6.1-sol` or `gpt-6-luna` when advertised.
Kuru has no `astra`, `sol`, `terra` or `luna` shorthand aliases.

The pinned catalog supplies verified API limits and prices for
[GPT-6.1 Sol](https://developers.openai.com/api/docs/models/gpt-6.1-sol) and
[GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna), with
subscription prices labelled API-equivalent. Subscription limits come from the
subscription catalog. New models remain selectable when pinned prices or
tokenizer mappings are absent; context sizing then uses its labelled fallback.

With the default shortcuts, <kbd>F2</kbd> selects a model and <kbd>F3</kbd>
selects effort. In plain mode, send an empty line at **You>** and choose
**Model** or **Effort**. Both pickers accept a typed filter. Selecting
`default` clears the explicit effort setting.

For one invocation, replace `MODEL_ID` with an exact model ID. Add `--effort EFFORT` only when you know the model supports that level.

<ExampleSwitch kind="provider" follow>

<template v-slot:codex>

```sh
kuru --provider codex --model MODEL_ID --effort EFFORT
```

</template>

<template v-slot:responses>

```sh
kuru --provider responses --model MODEL_ID
```

</template>

<template v-slot:anthropic>

```sh
kuru --provider anthropic --model MODEL_ID
```

</template>

<template v-slot:compatible>

```sh
kuru --provider local --model MODEL_ID
```

</template>

</ExampleSwitch>

Kuru remembers terminal choices for the project. Command-line overrides are temporary.
See [configuration precedence](/reference/configuration#precedence).

## Use the Responses API

Make an API key available through `OPENAI_API_KEY` using your environment or secret manager, then discover model IDs:

```sh
kuru --provider responses models
kuru --provider responses --model MODEL_ID
```

This provider calls the [OpenAI Responses API](https://developers.openai.com/api/reference/resources/responses/). Its model catalog does not advertise a default chat model or reasoning effort capabilities, so select a suitable model explicitly. An empty effort list does not mean every effort is supported; provider validation errors remain authoritative.

For this provider, `api_key_env` changes the environment variable name, and
`api_base` changes the API base URL. Put the variable name in configuration,
never the key itself. ChatGPT credentials are not sent to this configurable
endpoint, and setting an API key does not change the selected provider.

## Use Anthropic Messages

Make `ANTHROPIC_API_KEY` available to the process that starts Kuru. Keep
the value in your environment or secret manager. Use these commands to
check local key availability and list models on your account.

```sh
kuru --provider anthropic auth
kuru --provider anthropic models
```

Replace `MODEL_ID` with an ID from that list to start an interactive conversation.

```sh
kuru --provider anthropic --model MODEL_ID
```

For a single prompt, the following command sends a paid
request using the [Messages API](https://platform.claude.com/docs/en/api/messages/create).

```sh
kuru --provider anthropic --model MODEL_ID run 'Summarize the active project instructions.'
```

You can save
the model choice for this provider. With no explicit or remembered model,
automatic selection stops before contacting the service.

Kuru sends text and tools to this route. Images are unsupported. Each part
keeps its own context. Kuru marks the shared instructions and growing
conversation for caching. The service decides whether to cache them.
`/cost` shows cache reads and reported writes as parts of total input.

For a different Messages endpoint, configure its own
[named connection](/reference/configuration#named-providers). Review the
destination and key variables before approving a project's connection.
If you configure an [ordered key pool](/reference/configuration#ordered-api-keys),
`auth` checks the first key. An authentication failure leaves the other keys
and connections untouched.

## Use a Chat Completions server

Choose a file for the [named connection](/reference/configuration#named-providers).

<!-- @include: ../reference/configuration.md#choose-file -->

For example, a server on your computer might use this address.

```toml
[providers.local]
protocol = "chat-completions"
api_base = "http://127.0.0.1:11434/v1"
```

```sh
kuru --provider local doctor
kuru --provider local models
kuru --provider local --model MODEL_ID
```

Replace `MODEL_ID` with the exact ID of a model you have available. If the
server does not implement model listing, you can still give the ID directly.
For an authenticated service, add `api_key_env` with the name of its own
environment variable. Omitting it sends no authorization header. Use HTTPS
for remote endpoints and select only servers you trust with your context.

Choose a model and server that can stream text and function calls. You can
[declare missing capabilities](/reference/configuration#model-assumptions)
for a text-only model. Image input is unavailable here. Kuru sends only
the current part's private thinking back to that server during its tool
rounds. It discards the thinking after the exchange. Servers requiring
thinking from an earlier conversation may refuse a later request.

Kuru's protocol fixtures cover [Ollama](https://docs.ollama.com/api/openai-compatibility)
without a key, [vLLM](https://docs.vllm.ai/en/stable/features/tool_calling/)
with parallel calls and [DeepSeek](https://api-docs.deepseek.com/guides/thinking_mode)
with private reasoning.

In a separate live test on macOS arm64, Ollama 0.35.1 with
`qwen3:4b-instruct-2507-q4_K_M` completed a streamed turn. The model used
`file_read` to retrieve a fresh token and returned it in the reply. Other
model and server combinations may handle tools differently.

## Try the pool offline

```sh
kuru --provider demo --mode jungian
```

The demo provider requires neither network access nor credentials. Kuru's bundled Dolt engine supports a first offline conversation with an empty cache. The demo lets you explore the interface, framework choices, memory, and session controls. Its predictable responses do not test live model access.
