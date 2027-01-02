# Frequently asked questions

## Where can I run Kuru?

Kuru runs in a terminal on Apple Silicon Macs, x86-64 and ARM64 Linux,
and supported x86-64 and ARM64 Windows systems. Check the [platform
table](./installation#supported-platforms) for the Windows versions and
the archive matching your machine.

## How large is the download?

Each download includes Kuru, the compressed Dolt engine for your platform,
an English speech model for [local dictation](../reference/commands#dictate-a-draft-or-hear-an-answer)
and licenses.
Check the size beside your platform on the [release
page](https://github.com/replygirl/kuru/releases). Allow extra space for
the installed executable, the extracted engine cache and project history.
The [installation guide](./installation) explains what gets installed.

## Do I need a subscription or an API key?

By default, Kuru uses your ChatGPT subscription. [Sign in with `kuru login`](./first-conversation#connect-a-provider) and launch with `kuru`. For API access, [choose OpenAI or Anthropic](./authentication) and supply a key in your environment.

A [Chat Completions server](./authentication#use-a-chat-completions-server) can work without a key if the server allows it. You can also [try the interface offline](./first-conversation#try-it-offline) with fixed replies.

## Can I use a screen reader?

Start `kuru --plain` in an interactive terminal. Kuru writes chat to
scrollback and offers numbered choices. At **You>**, send an empty line
to see the controls. Anyone who can read your scrollback may also see
private reviews. See [accessibility](../reference/commands#accessibility)
for shortcuts and settings.

## What changes when I switch modes?

A mode sets the parts, their roles and the rules for how they interact.
The six [built-in frameworks](../concepts/frameworks) are IFS, Polyvagal,
Freudian, Jungian, Transactional Analysis and Dialogical Self. Use
`/modes` to inspect available definitions, including [mode files](../reference/authored-modes).

Switching with `/mode` keeps your conversation, clears the current focus
and ends any active exercise. Kuru remembers the choice for this project.
[Resuming a session](../concepts/sessions#resume-a-conversation) restores
that session's mode.

## Where are conversations and sign-in data stored?

Each project has a separate versioned history under the local Kuru data
directory. Kuru keeps [ChatGPT sign-in](./authentication#where-your-sign-in-is-kept)
in the operating system credential store or, on hosts without one, in a
private file.

Run `kuru profiles` to check your selected [local user and
directories](../concepts/data-privacy#local-user-profiles). Profiles
separate conversations and settings. Anyone using the same operating
system account can select another profile.

## What leaves my machine?

A remote provider can receive your prompt, relevant history and tool
results. Parts can use different providers, and a configured fallback can
send a request to another service. Check `/model @` for assignments and
`/cost` for the providers used. Review [where a request goes](../concepts/data-privacy#where-a-request-goes)
and [tool permissions](../reference/tools) before sharing sensitive data.

## Does shell execution run in a sandbox?

The [default shell profile](../reference/tools#shell-profiles) is unrestricted.
An approved command can access your private state. Check the command
and working directory before approving it. Kuru refuses a requested
profile it cannot enforce. See the [threat model](../concepts/threat-model).

## How do I remove data?

History does not expire automatically. Removing a session hides it from
ordinary listings and allows restoration. Forgetting a note removes it from
active memory while older revisions remain. Purging a project removes its
managed store and revisions. Backups, exports, original migration inputs and
other projects stay separate. None of these actions guarantees physical
erasure. Read the [retention and deletion guidance](../concepts/data-privacy)
before choosing an action.

## Can the doctor test my key or repair memory?

Plain `kuru doctor` checks local evidence. It can report whether a selected
key variable contains usable text and ask an existing memory owner for
status. It leaves a cold database closed and makes no provider request,
sign-in refresh or repair. Find your [report result](./troubleshooting#report-states-and-exit-codes)
to see what to try next.

Use `kuru doctor --online` to check for an update and test access to the
selected provider's catalog. It sends no prompt and leaves an expired
sign-in untouched. To see model IDs, run `kuru --provider NAME models`.
The [online results](./troubleshooting#online-checks) explain how to retry
without exposing a key or changing the memory store.
