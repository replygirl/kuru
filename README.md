# Kuru

<!-- kuru-shell-support-format: 1 -->

**A harness for composite agents**

You talk to one agent in your terminal. Its parts work as peers. They
can use tools, ask each other for help and reply alone or together.

Choose a [mode](docs/modes.md) or [write your own](docs/modes.md#try-the-workshop)
to decide how the parts interact.

[Get started](https://replygirl.github.io/kuru/guide/first-conversation) · [Install](docs/install.md) · [Terminal controls](docs/interface.md) · [Documentation](https://replygirl.github.io/kuru/) · [Development](docs/development.md)

## Example

> Can two parts reply together?

Restorer asks Guardian for help. Guardian reads `parts.md` and
`modes.md`. The two parts agree on a reply.

> **Alliance · Restorer + Guardian**
>
> Yes. In IFS mode, parts in an alliance can send one reply if they agree on the wording.

## Get started

[Choose an installer and a provider](https://replygirl.github.io/kuru/guide/first-conversation) or follow the default path
below. With [mise](https://mise.jdx.dev/getting-started.html) active, install
Kuru and open a terminal in the directory where you want to work.

```sh
mise use -g github:replygirl/kuru
kuru --version
```

### Start a conversation

Sign in with your ChatGPT subscription in the browser Kuru opens. Then launch
Kuru in the same terminal. A fresh install selects a model automatically.

```sh
kuru login
kuru
```

Type a question **inside Kuru** and press Enter. For example, ask
“What should we check before rolling back a database migration that stopped
halfway through?” A live turn can make several model requests. Review any
workspace and provider prompts before sharing project context.

Use `/drivers` to [see what shaped the reply](docs/usage.md#what-shaped-a-reply)
and `/parts` to inspect the peers. Exit with `/quit`. Run `kuru --continue` in
the same directory to return to the conversation.

### Try it offline

After installation, `kuru --provider demo` lets you check the interface
without credentials. It echoes your input and reports the peers. Use a
[live provider](https://replygirl.github.io/kuru/guide/first-conversation#connect-a-provider) for answers to your questions.

## Install

### mise

The [getting started commands](#get-started) select the native executable
globally. To select an exact release,
use `mise use -g github:replygirl/kuru@VERSION`. Replace `VERSION` with a full
`major.minor.patch` version from [releases](https://github.com/replygirl/kuru/releases)
that includes an archive for your platform. Exact versions also bypass mise's
release-age cooldown for newly published releases.

### macOS and Linux

Install the latest native release into `~/.local/bin`:

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.sh | bash
export PATH="$HOME/.local/bin:$PATH"
kuru --version
```

The installer selects your platform, verifies the archive checksum, and replaces
the executable atomically.

### Windows

In Windows PowerShell 5.1:

```powershell
irm https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.ps1 | iex
$env:PATH = "$env:LOCALAPPDATA\Programs\kuru\bin;$env:PATH"
kuru --version
```

Add that installation directory to your user `PATH` for future terminals. Binary
installation needs no separately installed compiler or MSVC redistributable.
The native targets are macOS arm64, Linux arm64 and x86-64, and Windows x86-64
and arm64 (Windows 11 on Arm);
see [installation and updates](docs/install.md) for platform requirements,
version selection, destinations and offline installation.

Kuru includes its native Dolt engine and licenses. First memory use extracts them
locally, including offline. See [memory storage](docs/memory.md) for migration
and revision history.

### From source

Building requires mise, a C compiler for the legacy SQLite importer, and standard
platform build tools. The source installer prepares the pinned Rust toolchain
and bundled engine input:

```sh
git clone https://github.com/replygirl/kuru.git
cd kuru
bash scripts/install.sh --source
```

On Windows, install the Visual Studio C++ Build Tools and Windows SDK, then run
`& .\scripts\install.ps1 -Source` from the checkout. The source installers prepare
their build inputs through package-owned mise tasks.

The executable installs into `~/.local/bin` on macOS/Linux or
`$env:LOCALAPPDATA\Programs\kuru\bin` on Windows. To choose another destination
on macOS/Linux:

```sh
KURU_INSTALL_DIR="$HOME/.local/bin" bash scripts/install.sh --source
```

On Windows, pass `-InstallDir C:\Tools\kuru\bin` to the source entrypoint.

For the repository's pinned maintainer toolchain and mise tasks, see
[development](docs/development.md).

## Provider options

The default `codex` provider connects directly to ChatGPT. Use
`kuru login --no-browser` to open the URL yourself, or `kuru login --device`
for device authorization. `kuru auth` shows redacted status and `kuru logout`
signs you out. See [credential storage](docs/configuration.md#authentication).

For API access, keep `OPENAI_API_KEY` or `ANTHROPIC_API_KEY` in your
environment. [Choose a provider](https://replygirl.github.io/kuru/guide/first-conversation#connect-a-provider)
to see model discovery and launch commands, including named Chat Completions
servers. Repeat the provider and model flags for each launch or
[save your defaults](https://replygirl.github.io/kuru/reference/configuration#save-your-defaults).

Use `kuru --help` for current CLI flags and commands. In interactive chat,
[Auto](docs/configuration.md#automatic-review) can approve a requested
write once. Use `/permissions explicit` to handle unresolved actions yourself.
Unrestricted shell commands ask you by default. Approved commands use the
[unrestricted shell profile](docs/configuration.md#shell-profiles) unless
you select another. [Configuration](docs/configuration.md)
describes permissions, budgets, models, MCP servers and external agents.

## How the pool works

Kuru is written in Rust. Each part has private memory, can address other
parts according to the mode, and can form a temporary relationship with
its own speaking identity and durable history. Choose IFS, polyvagal,
Freudian, Jungian, Transactional Analysis or Dialogical Self to change how
the pool works. A mechanical scheduler enforces budgets. No model supervises
the others.

Kuru treats psychological frameworks as computational metaphors. It does not
claim consciousness, reproduce a human nervous system, or provide therapy.

IFS starts with Self, managers, firefighters and exiles; the other modes supply
their own roles. Parts report modeled state and propose peer messages or
relationships. Protection, polarization and alliance groups contain two to four
parts and can become the user-facing identity. Their memories are separate
from both the shared conversation and each member's private history.

Where a mode permits roster changes, dreaming gathers bounded proposals
to add or retire parts. Retired
histories remain stored, each framework role remains represented, and topology
changes can be reversed. Sessions persist locally in versioned Dolt databases. Jungian collective
memory is scoped to the project in this first version.

Read [usage and terminal controls](docs/usage.md), [architecture](docs/architecture.md), [protocols and tools](docs/protocols.md),
and [development](docs/development.md) for boundaries and extension points.

## Repository

| Path | Responsibility |
| --- | --- |
| `apps/kuru-tui` | Terminal UI and `kuru` executable |
| `apps/kuru-docs` | VitePress docs and its local Node/npm dependencies |
| `packages/kuru-core` | Frameworks, configuration and shared contracts |
| `packages/kuru-memory` | Managed Dolt and private versioned memory |
| `packages/kuru-platform` | Checked filesystems and Windows process/IPC primitives |
| `packages/kuru-archive` | Bounded archive codecs shared by delivery and memory |
| `packages/kuru-connectors` | Providers, tools, MCP and outbound A2A |
| `packages/kuru-runtime` | Actor pool, peer routing, relationships and dreaming |
| `packages/kuru-delivery` | Native installation, release and repository tooling |
| `openspec` | cospec change workflow and capability specifications |
| `scripts` | Small installation and commit-hook shell entrypoints |

CI and hk run format, Clippy, typecheck, tooling, cospec and docs as independent
checks; CI also runs behavioral coverage. `mise run coverage` runs the test suite
with a 95% workspace line-coverage gate; `mise run check` is an optional local aggregate.
Each app/package owns its mise tasks; root commands are aliases and
aggregations. Releases use a manual workflow with conventional-commit versioning
and Communiqué notes; nothing is published by local setup.
The [verification record](docs/verification.md) includes measured coverage,
live OpenAI checks and installation results.

Development follows [aligned-team/cospec](https://github.com/aligned-team/cospec)
as its reference standard. See [contributing](CONTRIBUTING.md) for the branch,
review and cospec workflow, and [security](SECURITY.md) for private reporting.

MIT licensed.
