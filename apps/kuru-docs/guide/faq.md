# Frequently asked questions

## Where can I run Kuru?

Kuru runs in a terminal on Apple Silicon Macs, x86-64 and ARM64 Linux,
and supported x86-64 and ARM64 Windows systems. Check the [platform
table](./installation#supported-platforms) for the Windows versions and
the archive matching your machine.

## How large is the download?

Each download includes Kuru, a compressed copy of the full Dolt engine for
one target and their licenses. The engine accounts for part of the download.
Check the size beside your platform on the [release
page](https://github.com/replygirl/kuru/releases). Allow extra space for
the installed executable, the extracted engine cache and project history.
The [installation guide](./installation) explains what gets installed.

## Do I need a subscription or an API key?

Choose the route you want. `codex` signs in directly with a ChatGPT
subscription through Kuru. `responses` reads an API key from the selected
environment variable. Each uses its own credentials. The `demo` provider
lets you try the interface offline with scripted replies. See
[authentication](./authentication).

## What changes when I switch modes?

A mode sets up the parts, their roles and the rules for how they interact.
You can compare the four [frameworks](../concepts/frameworks) before
choosing one. Changing modes keeps the project history. Resuming an
existing session restores its own mode. See [sessions](../concepts/sessions).

## Where are conversations and sign-in data stored?

Each project has a separate versioned history under the local Kuru data
directory. ChatGPT sign-in lives separately from project memory. The
[location guide](../concepts/data-privacy) lists defaults and overrides.
Protect this directory as private application data. A part's access to its
own history does not give other parts the same access.

## What leaves my machine?

With a remote model, Kuru sends the selected request context to the
configured provider. It can include prompt text, relevant history and
tool results. Network tools, external agents, configured servers and
update checks can also contact other systems. Review [data and
privacy](../concepts/data-privacy) and [tool permissions](../reference/tools)
before working with sensitive data.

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
key variable is populated and ask an existing memory owner for status. It
leaves a cold database closed and makes no provider request, sign-in refresh
or repair. Find your [report result](./troubleshooting#report-states-and-exit-codes)
to see what to try next.

Use `kuru doctor --online` to make one authenticated model listing and
check for an update. A successful listing confirms catalog access only.
An expired sign-in stays untouched. The [online results](./troubleshooting#online-checks)
explain how to retry without exposing a key or changing the memory store.
