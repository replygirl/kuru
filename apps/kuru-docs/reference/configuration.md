# Configuration

Kuru uses typed TOML. Run `kuru config` to inspect configured values and CLI overrides. MCP environment values are redacted, and saved project mode, model, and effort preferences are omitted so this command never opens or provisions memory. The stderr notice identifies that omission. Unknown keys, unsupported providers, invalid types, and invalid bounds produce an error rather than being silently ignored.

## Save your defaults

[Connect your provider](/guide/first-conversation#connect-a-provider) first. To use it again with just `kuru`, choose where to save its settings.

<!-- #region choose-file -->

<ExampleSwitch kind="scope">

<template v-slot:user>

**User** · Run `kuru profiles` and open `config.toml` in the **Personal settings** directory. For the default user, use `$XDG_CONFIG_HOME/kuru/config.toml` if set. Otherwise use `~/.config/kuru/config.toml` on macOS or Linux and `$env:APPDATA\kuru\config.toml` on Windows.

</template>

<template v-slot:project>

**Project** · Edit `.kuru/config.toml` in the project root. Commit it to share these settings. Review [workspace trust](/reference/configuration#workspace-trust) before activating project settings.

</template>

<template v-slot:local>

**Local** · Edit `.kuru/config.local.toml` in the directory you open as the project. Keep this file untracked. Kuru rejects a tracked local file. This layer overrides remembered project choices.

</template>

</ExampleSwitch>

<!-- #endregion choose-file -->

Put the top-level `provider` and `model` entries before any tables. Replace existing entries instead of adding a second copy.

<ExampleSwitch kind="provider">

<template v-slot:codex>

ChatGPT with automatic model selection is already the default on a fresh install. To make that choice explicit, use these settings.

```toml
provider = "codex"
model = "auto"
```

</template>

<template v-slot:responses>

Use an OpenAI Responses model ID in place of `MODEL_ID`. Keep `OPENAI_API_KEY` in your environment.

```toml
provider = "responses"
model = "MODEL_ID"
```

</template>

<template v-slot:anthropic>

Use an Anthropic Messages model ID in place of `MODEL_ID`. Keep `ANTHROPIC_API_KEY` in your environment.

```toml
provider = "anthropic"
model = "MODEL_ID"
```

</template>

<template v-slot:compatible>

Use the name of your [Chat Completions connection](#named-providers) and a model it serves. If you already defined `[providers.local]`, keep just one copy of the table.

```toml
provider = "local"
model = "MODEL_ID"

[providers.local]
protocol = "chat-completions"
api_base = "http://127.0.0.1:11434/v1"
```

</template>

</ExampleSwitch>

Restart Kuru to pick up file edits. Check `/config` inside the session if a [remembered choice](#remembered-choices) takes precedence.

### Save a mode in this scope

<ExampleSwitch kind="scope" follow>

<template v-slot:user>

For the active user, put a mode at the top level of the same file.

```toml
mode = "jungian"
```

</template>

<template v-slot:project>

From the project root, save a mode in the shareable `.kuru/config.toml`.

```sh
kuru config set mode jungian --project
```

</template>

<template v-slot:local>

From the project root, save a mode in the untracked `.kuru/config.local.toml`.

```sh
kuru config set mode jungian --local
```

</template>

</ExampleSwitch>

`kuru config set` supports mode, model and effort in project and local files. Use TOML for user defaults and for the provider itself. See [saving choices in a file](#saving-choices-in-a-file).

## Precedence

Later layers take precedence:

1. Built-in defaults.
2. Externally provisioned managed defaults from `KURU_MANAGED_CONFIG`.
3. User defaults at `$XDG_CONFIG_HOME/kuru/config.toml` when set; otherwise `~/.config/kuru/config.toml` on macOS/Linux or `$env:APPDATA\kuru\config.toml` on Windows.
4. Ancestor `.kuru/config.toml` files, from outermost to nearest directory.
5. Remembered interactive choices for the project.
6. Untracked `.kuru/config.local.toml` at the canonical project root.
7. An explicit `--config PATH` file.
8. Repeatable typed `-c key=value` values.
9. Dedicated command-line flags.

Kuru chooses the [local user](../concepts/data-privacy#local-user-profiles)
before reading these layers. The paths above apply to `default`. For
`--profile robin`, put personal settings in `kuru.ids/u-robin/config.toml`
under the same Kuru configuration directory. `kuru profiles` shows the
active locations. Keep extra `--config` files outside user profile
directories. The original `default` settings can be hard-linked to an
ordinary dotfile. Named settings and explicit `--config` files must have
only one hard link. Default settings cannot alias a named user's settings.
Workspace settings cannot select or remember a local user.

Tables merge recursively; arrays replace earlier arrays. Each configuration file is limited to 256 KiB, and combined input to 1 MiB.

The automatic local file must be a checked regular file and, inside a Git
worktree, absent from Git's index. Tracked files are rejected. If Git cannot
establish untracked status, use explicit `--config PATH`; ordinary Kuru use
does not require Git when the optional local file is absent. `-c` accepts TOML
values, for example `-c max_rounds=4 -c memory.offline=true`, and rejects
unknown keys or invalid types.

`KURU_MANAGED_CONFIG` must identify an absolute file outside the workspace.
Its `[defaults]` table uses ordinary keys as lower-priority preferences. Its
`[constraints]` table locks schema-valid values exactly after saved choices,
local files and CLI overrides; arrays and each named MCP server table lock
atomically. An external-agent endpoint locks by alias, so other aliases may be
added. An empty managed table locks that table as empty. A
conflict is an error before the affected authority activates. See the
[managed schema](/configuration.v1.schema.json#/$defs/managed).

[Configuration Schema v1](/configuration.v1.schema.json) describes the
JSON-equivalent structure for editor and tooling support. Kuru's TOML parser and
native semantic validation remain authoritative, especially for URL and
cross-field restrictions. Unknown keys are rejected: a configuration that needs
a new key requires a newer Kuru version and never silently changes authority.

For standing instructions across projects, put `AGENTS.md` beside your user defaults, for example at `$XDG_CONFIG_HOME/kuru/AGENTS.md`. Kuru reads it once at launch, including for headless runs. It appears before project instructions without requiring workspace approval or affecting existing grants. More local project instructions take precedence, and your conversation takes precedence over both. The text grants no tools or permissions. It can contain up to 256 KiB of UTF-8 and treats import lines literally.

A link to a checked regular file outside the project and private state is allowed. Kuru reports and omits the whole file if it is unsafe, invalid or too large. If the user directory overlaps the project or its origin is uncertain, Kuru omits the affected user instructions, skills and commands with a notice. Built-in file tools cannot write into a user configuration directory inside the project.

Ancestor and project-root `AGENTS.md` and `CLAUDE.md` files provide project instructions, with nearer files taking precedence. A standalone `@relative/file.md` line imports a checked Markdown file at that position, within the original instruction file's directory tree. Imports inside fenced code stay literal. During actor file work, nested files become applicable only when the actor reaches an individually authorized path; Kuru reviews their complete authority manifest before using them. Direct `kuru tool` commands do not activate actor instructions.

## Environment references

In a personal configuration file, you can keep machine-specific values
out of a shared template. For example, this entry uses a local search
program and passes it the literal argument `${PAYLOAD}`.

```toml
model = "${KURU_EXAMPLE_MODEL:-auto}"

[mcp.search]
command = "${KURU_EXAMPLE_PROGRAM:-indexer}"
args = ["--root", "${KURU_EXAMPLE_ROOT:-.}", "--literal", "$${PAYLOAD}"]
env.REGION = "${KURU_EXAMPLE_REGION:-local}"
```

Use `${NAME}` for a required variable or `${NAME:-text}` to supply text
only when the variable is unset. An empty value counts as set. Names start
with an ASCII letter or underscore and contain only letters, digits and
underscores. Kuru substitutes once, after parsing TOML. Spaces stay inside
one argument. Values cannot introduce more references, arguments, keys or
options in the configuration. Defaults cannot contain nested references.
There is no shell evaluation by Kuru. A shell you explicitly launch still
interprets its own input.

Repository commands can use the same literal escape after workspace
review. They cannot substitute environment variables into their targets.
An enabled stdio server that uses a reference remains outside the scope of
`kuru mcp status`, which inspects HTTP authorization. Missing external agent
settings are reported locally on stderr, including during `kuru mcp serve`.

When upgrading, check any command that already passes
`${` to a shell or child. Write `$${` in its place to preserve the literal
opening characters. Quote inline settings to protect them from your
shell, for example `-c 'model="${KURU_EXAMPLE_MODEL:-auto}"'`.

| Setting                                                                                                    | Receiver and visibility                                                                                                                                                                     |
| ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `model` and `effort`, including in `provider_chain`, `part_models`, `codex_parts` and `codex_deliberation` | The provider, status, history and usage records can see the effective choices. Use nonsecret values.                                                                                        |
| `api_base` for an API connection, MCP `url`, `external_agents.NAME`                                        | The corresponding HTTP client sends requests to that address. The provider approval identifies the effective origin and a digest. Use a public origin and keep credentials out of URLs.     |
| `memory.dolt_binary`, `memory.cache_dir`                                                                   | Use nonsecret absolute paths. The private service and operating system see them. Recovery instructions and private cleanup diagnostics can identify retained files inside the engine cache. |
| `command` and `args` in hooks, MCP and language servers                                                    | The selected child receives the executable and argument vector. Process listings and the child's own output may reveal them.                                                                |
| `mcp.NAME.env.KEY`                                                                                         | That child receives the value in its environment. Existing inspection redaction still applies.                                                                                              |
| MCP OAuth `client_id` or `client_metadata_url`                                                             | The authorization service receives this public client identity. Use `client_secret_env` for a secret.                                                                                       |

Managed defaults, personal and explicitly selected configuration,
untracked project-local settings, typed `-c` values and dedicated model
flags use the same syntax. Automatic repository files may reference only
model and effort. Reviewing those names and their written expressions is
required even if you trusted the project before. Review authorizes reading
the named variables, whose nonsecret values may vary between runs. Move
executable, argument, path and endpoint references into a personal layer.

Kuru still reviews a language server for the current checkout, even when
the command comes from your own file. A personal setting can also combine
with project settings in one reviewed target. For these targets Kuru binds
the selected values to the approval using a digest. Review shows variable
names. Changing a value requires a new review. This never reads a project
model or effort reference before approval.

Kuru rejects references in keys, policy choices, permission rules, tool
filters, managed constraints and fields that already name a variable.
A name reserved for an API key, static header or OAuth secret anywhere in
the input layers is off limits even when an override replaces that field.
Keep using the dedicated credential fields. Prompt files and saved model
choices are literal.

`kuru config` and workspace review use the written settings and preserve
redactions. They do not require the variables to exist. Each invocation
captures a variable on first authorized use. Only effective settings need
values. Kuru checks the resulting text against the same limits and managed
locks as literal text. Missing values report their source and variable
name. A missing server or agent setting makes that alias unavailable.
Disabled servers perform no lookup. A missing required value elsewhere
stops the dependent operation before Kuru runs it.

## Skills and custom prompts

Put a skill at `.agents/skills/NAME/SKILL.md` in the project or `skills/NAME/SKILL.md` under Kuru's user configuration directory. YAML frontmatter between `---` lines must contain a lowercase, matching `name` and a `description`. Kuru reads only this checked metadata at startup and offers the effective catalog to the actor. The actor's `skill_load` tool selects one body and, optionally, one direct `references/FILE.md` in that skill. Project skill metadata joins the base workspace trust manifest; selecting project body/reference bytes triggers the existing once/persist/deny review of the complete extended manifest before the actor receives them. A headless call without a matching grant or `--trust-workspace-once` receives a trust-required result. User-configuration skills are caller inputs, still subject to checked capture and size limits.

Project `.kuru/commands/NAME.md` and user-configuration `commands/NAME.md` files register custom terminal prompt commands with the same frontmatter and a nonempty Markdown body. Built-ins win collisions, then project entries, then user entries. Effective project command bytes join the base workspace trust manifest; their names appear in `/help` and Tab only after that trust preflight. Running `/NAME arguments` sends the captured prompt and literal arguments as an ordinary user turn. Skill text, `allowed-tools`, custom commands and scripts grant no file, shell, MCP or network capability.

Discovery examines at most 256 entries per source directory and retains 64 skills and 64 commands. Skill frontmatter is capped at 8 KiB per file and 64 KiB total, command files at 64 KiB each and 256 KiB total. A selected skill body or direct reference is capped at 256 KiB per file; the active material union is capped at 128 sources and 1 MiB. Invalid or over-limit catalog entries are omitted with bounded notice; invalid or changed selected material is refused without partial disclosure.

## Conversation profiles

Write `profiles/NAME.md` under Kuru's user configuration directory, or
`.kuru/profiles/NAME.md` in the project. For example, save the following as
`brief.md`.

```markdown
---
name: brief
description: Give short answers
---

Lead with the conclusion. Use short paragraphs.
```

Use a matching name of up to 64 lowercase ASCII letters, digits and single
interior hyphens. `default` is reserved. Include a printable description
of 1–1024 characters and a nonempty UTF-8 Markdown body. Each file may use
up to 8 KiB including frontmatter. Kuru checks at most 256 entries per
directory and keeps up to 64 effective profiles totaling 256 KiB. Invalid
files are omitted with a notice.

Project definitions take precedence and require [workspace trust](#workspace-trust).
Select `/profile brief` to use the example from the next turn. Approval
alone never selects a profile. Kuru keeps the reviewed text fixed during
this launch. The session and project preferences save the name and a
fingerprint of the instructions and source kind. After a change, select
the profile again or use `/profile default`. A profile grants no access to
tools or private memory.

## Workspace trust

The optional `[packages]` table maps up to 32 [package names to exact SHA-256 digests](./packages#suggest-packages-to-collaborators).
Each automatic declaration appears in the trust review. Missing packages remain
optional. Trusting a checkout never installs a package.

Kuru reviews effective process, mutation, executable, credential-route, and endpoint authority supplied by automatic ancestor `.kuru/config.toml` files before activation. The trust subject is the exact canonical `-C` directory and its current native identity; approval does not cover a parent, child, or replacement directory. User defaults, externally managed policy, an untracked project-local file, explicit `--config`, and CLI flags are deliberate inputs and normally authorize their own effective values. Language servers also require review of the exact checkout, because they can run project code. They do not approve any remaining repository-origin claims.

```sh
kuru -C /path/to/project trust status
kuru -C /path/to/project trust approve
kuru -C /path/to/project trust approve --yes
kuru -C /path/to/project trust revoke
kuru -C /path/to/project --trust-workspace-once tools
```

Persistent base approval covers the complete current startup authority manifest. Any effective ancestor authority value added, removed, or changed invalidates that base approval; ordinary mode, model, effort, budget, dreaming, offline-memory, and timeout changes do not. Path-qualified nested approvals bind their own complete extended manifests and must be reviewed again when those sources change. A command may use the applicable subset of a matching complete record. Stored claim digests are audit data, not separate grants.

`--trust-workspace-once` approves only the invoking command's applicable subset and writes nothing. `trust status` and an absent `trust revoke` create no trust state. Noninteractive commands fail promptly unless a complete stored approval matches or the one-time flag was supplied. Before the terminal UI enters its alternate screen, it offers continue once, approve the complete configuration, or cancel.

If an actor reaches new nested instructions, the terminal offers a separate workspace-instruction review: continue once, persist the complete manifest, or deny. This review never grants a file-tool permission. A nested persistent grant binds the exact active source set and complete manifest while leaving root-only startup approval intact; ordinary `trust revoke` removes both. Headless `run` needs a matching stored approval or explicit `--trust-workspace-once` for newly reached paths. Newly instructed writes and deletes return a replan result before any file change, and later calls from the same pre-discovery response make no change.

| Commands                                           | Automatic ancestor authority checked before activation                                                                                 |
| -------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `login`, `logout`, `config`, `trust ...`, `update` | None. Login/logout use fixed ChatGPT authentication; config omits saved preferences; revoke works even if current config is malformed. |
| `auth`                                             | Selected API connection and its own key setting. Other providers remain unchecked.                                                     |
| `sessions`, `memory ...`, `undo-dream`             | Configured memory executable and cache paths                                                                                           |
| `models`                                           | Configured memory paths used for saved selections and the selected API connection                                                      |
| `tool`                                             | Configured memory paths used for saved selections, write/shell grants, and stdio/HTTP MCP configuration                                |
| `tools`                                            | Write/shell grants and stdio/HTTP MCP configuration; catalog inspection does not activate memory paths                                 |
| `run`, `dream`, `serve`, terminal UI               | All applicable project-instruction, memory, provider, write, shell, hook, MCP, and external-agent claims                               |

Review text and configuration diagnostics are bounded and escaped. They do not print MCP arguments or environment values, URL queries, credential values, or raw parser excerpts. Private approval records under `<data-dir>/trust/workspaces` contain root/manifest identities and digests, not configuration values, and remain outside Dolt and workspace tools.

Workspace trust authorizes settings. The default shell and stdio MCP children keep your process authority. Kuru revalidates the retained workspace before a pathname-based child launch. On Unix a directory can still change before the child selects its working directory.

## Lifecycle hooks

The [hook protocol and examples](/reference/hooks) show how to write a hook in POSIX shell or stock Windows PowerShell.

Configure ordered one-shot commands under `hooks.pre_turn`, `hooks.post_turn`, `hooks.pre_tool`, `hooks.post_tool`, and `hooks.speaker_selected`. Each command receives one versioned JSON request on stdin and returns one event-specific JSON decision. Pre hooks may allow, deny, or rewrite pending input or tool arguments; Kuru validates the final value through the ordinary budget, tool, root, and permission checks. Speaker hooks may observe or stop a validated selection. Post hooks may observe or add a bounded private annotation, but cannot change a settled answer, result, receipt, or effect. Failed post hooks are recorded separately and later post hooks continue.

```toml
[hooks]
max_invocations = 256
max_total_ms = 120000 # optional active-time limit
max_annotation_bytes = 262144

[[hooks.pre_tool]]
matcher = { tool = "file_*" }
command = "/path/to/review-tool"
args = ["--strict"]
timeout_ms = 5000 # optional elapsed-time limit
max_output_bytes = 65536
```

On `pre_tool` and `post_tool`, omit `matcher` to run for every tool. A `tool` pattern alone matches non-MCP names. Add an exact server alias to match original MCP names, as in `matcher = { alias = "repo", tool = "search_*" }`. Patterns are case-sensitive and support `*` and `?`. A skipped entry uses no hook budget.

Each event accepts at most 16 commands. By default Kuru stops a hook after five seconds without progress. An operation allows 1–1,024 hook invocations and 1–1,048,576 annotation bytes, with defaults of 256 and 262,144.

The example also sets two optional time limits. `timeout_ms` sets an elapsed-time limit of 1–120,000 milliseconds for the command, including when output keeps arriving. `max_total_ms` caps active hook time for the operation at 1–600,000 milliseconds. Omit it to leave aggregate time uncapped. Overlapping commands spend active wall time once, including cleanup. Inference and ordinary tool time do not spend it. Exhaustion blocks a pre hook and reports a post hook failure without changing settled work.

A higher configuration layer replaces each event array. An automatic ancestor hook command, matcher, event order, or bound joins the exact-root workspace trust manifest, so changing it requires review again.

All five events apply to conversations through `run`, `serve`, or the terminal UI. A standalone dream has real candidate-local `dream_suggest` calls, so only pre/post tool hooks apply there; no user-turn or selected-speaker event is invented. Dream annotations disappear if the candidate is abandoned. `kuru tool` and inspection commands do not run lifecycle hooks. Completed exact turn retries reuse the stored result without running hooks again.

Hook commands receive only their event payload and a finite compatibility environment, but they run with your ordinary filesystem, process, and network authority. They are not sandboxed plugins. A rewrite may change pre-turn input or pre-tool arguments, never the tool itself. The model sees only a rewritten pre-turn input, in that turn and in every later projection of it: later turns' transcript context for every part, resumed sessions, forks and compaction. If an interrupted turn is retried without a rewrite, later projections use the original that the retry sent. The public transcript, session history and session export keep the original. The private records that mark the rewrite are never sent to a provider. A full `kuru memory export` includes those records and the rewritten text, never the original. On Windows, a hook that runs stock PowerShell should set `timeout_ms` to allow for a cold PowerShell start, which can remain silent for more than five seconds. A Kuru process started by a hook reports its configured hooks as `suppressed` instead of running them. See the [published schema](/configuration.v1.schema.json) and the [tool reference](/reference/tools) for the surrounding permission contract.

## Saving choices in a file

Choose the [settings file](#save-your-defaults) to edit. For example, pin a model and restore its default effort. Replace `MODEL_ID` with an exact model ID for your provider.

<ExampleSwitch kind="scope">

<template v-slot:user>

Edit the active user's `config.toml`. Put these entries before any tables.

```toml
model = "MODEL_ID"
effort = false
```

</template>

<template v-slot:project>

From the project root, write the shared settings to `.kuru/config.toml`.

```sh
kuru config set model MODEL_ID --project
kuru config set effort --default --project
```

</template>

<template v-slot:local>

From the project root, write the untracked settings to `.kuru/config.local.toml`.

```sh
kuru config set model MODEL_ID --local
kuru config set effort --default --local
```

</template>

</ExampleSwitch>

For project and local changes, `kuru config set` accepts `-C` to select a different directory.

The command's default target, also selected by `--local`, is the untracked
`.kuru/config.local.toml`. Use `--project` for the shareable
`.kuru/config.toml` at the same root. When a local file is created in Git,
Kuru checks whether Git already ignores it and otherwise adds its path to
the repository's private `info/exclude`. A warning means the file was saved
but its exclusion could not be confirmed. Check `git status` before sharing.

Leaving out `effort` inherits the lower layer. `effort = false` requests
the provider default, including when another file sets an effort.
`kuru config set effort default` writes the literal name `"default"`.
Model and effort names can be newer than the local catalog.

The report names the target and any higher layer that wins. Remembered
choices can override the project file. The local file wins over remembered
choices. Explicit files, `-c` overrides and dedicated flags can still take
precedence. The shell command leaves remembered choices alone and never
opens memory or contacts a provider.

Kuru checks the merged settings, mode and managed constraints before saving
and preserves comments and unrelated settings. It refuses tracked local files,
links and conflicting edits. If a report says publication is uncertain, inspect
the target before you retry. Saving these choices grants no new authority.

From an idle terminal, `/config set mode jungian --project` makes the
same edit and then switches the live session. Use `/config set effort --default`
to reset effort locally. A successful switch also updates the remembered
choice. If the switch fails, the saved file stays in place. Plain `/config`
still shows the launch snapshot and the separate live values.

A picker, `/mode`, `/model` or `/effort` changes the running session and
remembers the choice without writing a file. If a higher layer wins on
relaunch with the same options, Kuru names it alongside the selection.

## Remembered choices

<kbd>F2</kbd>, <kbd>F3</kbd>, <kbd>F4</kbd> and their matching slash commands save model, effort, and framework choices immediately. They apply to the canonical project directory and selected data store. A symlink to that directory shares the choices; a different directory has its own.

Preferences live in the private Dolt store. A save failure is reported before the new choice becomes active.

Models and efforts are remembered together for each provider. Selecting a model uses its advertised default effort. Selecting `default` in the effort picker, or `/effort default`, clears an explicit effort.

CLI flags and an explicit configuration file override saved preferences for that invocation without replacing them. Interactive changes made during the invocation are saved normally. An explicitly selected different model uses the invocation's file effort or provider default, not another model's remembered effort; `--effort` still wins.

`--resume SESSION_ID` restores the conversation's framework even if a mode was supplied. It leaves the framework preference for future fresh conversations unchanged.

A [mode file](/reference/authored-modes) is selected by ID, for example `mode = "@workshop"`. Installing a project definition or editing its contents changes the workspace approval. Use `kuru modes` to see file errors and unavailable IDs.

## Codex choices by part

To give Reality its own pair in Freudian mode, substitute a model and effort from `kuru models`.

```toml
[codex_parts.freudian.Reality]
model = "model-id"
effort = "medium"
```

Use an exact ID from `/parts` or a unique active name within this mode. Quote TOML keys with spaces or punctuation. An inactive selector has no effect. Names follow their active holder. Saved choices follow the stable ID through retirement and restoration. Relationships have their own IDs.

The normal layer order applies to these pairs. An exact ID wins a tie with a name. A [saved pair](./commands#codex-part-settings) overrides a shared project file. A local or explicit override takes priority over a saved pair. Overriding only the effort keeps the saved model. Managed locks apply to the final choice for each part.

Setting `model = "auto"` for a Codex part in a file follows the resolved project model. Typing `/model @Reality auto` saves the current project model ID. If the project has no resolved model yet, choose one first.

Your pair takes precedence over a mode declaration. The six built-in modes declare no pairs. Otherwise the project choice applies, with one optional exception for drafts. These settings apply only to `codex`.

## Codex deliberation tier

To try a less expensive pair for drafts and peer tasks, choose a model and optional effort from `kuru models`.

```toml
[codex_deliberation]
model = "draft-model-id"
effort = "low"
```

Only parts that would use the project choice use this tier. Managed locks still apply. Speaking, advisory consultation, dreaming and compaction keep the ordinary pair. Removing this table restores the ordinary choice for drafts too.

The mode still decides who drafts. A different model or effort separates prompt cache keys. A smaller context window may require extra compaction. Check the [recorded costs and cached input](./commands#session-and-part-costs) to see the effect.

## Defaults

These are the default scalar values:

```toml
mode = "ifs"
provider = "codex"
model = "auto"
# assumed_context_window_tokens = 128000 # optional; omit to use the built-in fallback
# context_output_reserve_tokens = 8192 # optional; resolved from model/window when omitted
context_compaction_threshold_percent = 75
context_compaction_output_reserve_tokens = 1024
max_rounds = 3
max_tool_calls = 12
max_parallel = 4
dream_every = 8
dream_on_exit = true
max_parts = 16
allow_shell = false
allow_write = false
api_base = "https://api.openai.com/v1"
api_key_env = "OPENAI_API_KEY"
```

## Models and providers

| Key                                        | Accepted value                                                                                 |
| ------------------------------------------ | ---------------------------------------------------------------------------------------------- |
| `mode`                                     | `ifs`, `polyvagal`, `freudian`, `jungian`, `transactional`, `dialogical` or an available `@ID` |
| `provider`                                 | `codex`, `responses`, `anthropic`, `demo` or a configured name                                 |
| `model`                                    | Provider model ID; `auto` permits provider selection where supported                           |
| `effort`                                   | Optional provider-advertised string                                                            |
| `assumed_context_window_tokens`            | Optional 1–2,000,000 fallback for models with no advertised or pinned context window           |
| `context_output_reserve_tokens`            | Optional 1–2,000,000 reserve for the ordinary answer request                                   |
| `context_compaction_threshold_percent`     | 50–95; full pre-omission request percentage that triggers one compaction attempt (default 75)  |
| `context_compaction_output_reserve_tokens` | 1–2,000,000 output reserve for the separate accounted compaction request (default 1024)        |
| `api_base`                                 | Responses API base URL                                                                         |
| `api_key_env`                              | Environment variable containing the API key                                                    |

Use `kuru models` to discover current capabilities. Kuru preserves newly advertised effort strings. The Responses catalog does not supply a default chat model, so that provider requires an explicit `model` or `--model`.

Compaction keeps the current session's rolling summary mandatory and selects its
raw suffix strictly after that summary's cursor. The mode's existing own-history
grant also admits same-actor current summaries from other sessions. Those shared
summaries are optional whole records: Kuru keeps the newest suffix that fits and
reports older summary omissions separately. It never projects another session's
raw rows or producer-private reasoning records through this continuity path.

An unknown model remains selectable. Kuru resolves its context window from live
route advertisement, then a route-matched offline snapshot, then a
[model assumption](#model-assumptions), the optional fallback setting and
finally a labelled 128,000-token assumption. A known provider limit takes
priority. Prices stay unknown without a source. Codex subscription estimates
compare usage with equivalent API prices.

The default `codex` provider uses Kuru's own ChatGPT login and direct subscription
requests. The `responses` provider and named Responses connections use API
keys. Setting an API key does not change the selected
provider, and ChatGPT credentials are never sent to the configurable API base.

Kuru checks [project sharing](../guide/authentication#review-a-destination)
separately from workspace trust. The approval covers the project, its
physical store and the exact API endpoint and protocol. A new path, protocol
or host requires review. Aliases, models and keys at the same destination
share the decision.

Catalog requests allow 60 seconds to receive headers and 60 seconds between
body chunks. Remote providers allow up to 600 seconds for response
headers on each completion attempt. A progressing stream or catalog read
has no total time limit. A stream fails after 300 seconds without a wire
chunk. Turn and compaction calls also stop after 300 seconds without provider
progress, excluding a scheduled retry delay and time Kuru spends handling
events. Call, token and cost budgets still apply.

Provider diagnostics use fixed status and supported-code categories. Kuru does
not show remote error messages, unknown codes, raw parser input, or configured
endpoint queries. Kuru reads at most 8 KiB from a rejected response and
stops reading after two seconds without new bytes.

Ordinary retries require an explicit rejection before Kuru accepts a
response. HTTP 429, 500 and 503 can qualify. Messages also accepts
HTTP 529 for overload and requires an error object for every retry.
For HTTP 500 it requires `api_error`. A processing timeout or a
`false` value for `x-should-retry` stops a Messages request.

If the provider explicitly declines
[saved reasoning](../concepts/memory.md#saved-reasoning) before producing
output, Kuru can send the request once without those items. Both paths
share a per-credential limit of three provider sends and two delays.
Subscription credential rotation can bring the total to four application
sends. Missing
or invalid `Retry-After` values use equal jitter in the ranges 250–500
milliseconds and then 500–1000 milliseconds. A valid delay in seconds or a
canonical HTTP date can set a longer minimum. You can cancel that wait.
If the clock cannot represent the minimum, Kuru stops retrying. API
quota and billing failures, ambiguous transport results and errors after
partial output remain terminal. No other accepted stream failure permits a
replacement.

Subscription credential rotation is limited to one logical rotation per
operation. A token refresh may repeat once only after the pinned native HTTP/1
transport proves the first POST was not dispatched. That audited
connection-acquisition class can itself report a timeout, but a timeout or proxy
CONNECT observation alone proves nothing about dispatch. Responses and other
possibly dispatched results are reconciled against Kuru's private credential
record without replay. These bounds do not promise remote
request idempotency and do not add retry behavior to MCP or A2A transports.

An API key belongs in its configured environment variable. Kuru selects
the operating system credential store for ChatGPT. Only a host without a
credential service uses the private file under `auth/openai`. Use the same
`--data-dir` or `KURU_DATA_DIR` for login and chat. See
[sign-in storage](/guide/authentication#where-your-sign-in-is-kept).

## Named providers

Keep several model connections in one file. Choose one with the top-level
`provider`, a typed override such as `-c 'provider="studio"'`, or
`--provider studio`. To see the available models, run
`kuru --provider studio models`. To start a conversation, use
`kuru --provider studio --model MODEL_ID`. Each name has its own remembered
model and effort.

```toml
provider = "studio"
model = "team-model"

[providers.studio]
protocol = "responses"
api_base = "https://models.example.org/v1"
api_key_env = "STUDIO_KEY"

[providers.lab]
protocol = "responses"
api_base = "https://lab.example.org/v1"
api_key_env = "LAB_KEY"

[providers.local]
protocol = "chat-completions"
api_base = "http://127.0.0.1:11434/v1"

[providers.research]
protocol = "messages"
api_base = "https://models.example.org/v1"
api_key_env = "RESEARCH_MESSAGES_KEY"
```

Up to 64 sections can coexist. Names use 1–64 ASCII letters, digits, hyphens
or underscores. `codex` and `demo` have fixed connections. The built-in
`responses` accepts a section and keeps its default protocol, base URL and
key variable. Its `api_base` and `api_key_env` can also be written at the top
level. Choose one spelling of each field per layer. All `-c` arguments form
one layer.

The built-in `anthropic` connection uses `protocol = "messages"`,
`https://api.anthropic.com/v1` and `ANTHROPIC_API_KEY`. You can set a
different `api_base` under `[providers.anthropic]`. Set `api_key_env` for
one key or `api_key_pool` for an ordered list. Either setting replaces the
built-in key source. The protocol is fixed. Top-level Responses fields never
supply this connection.
Choose a model explicitly from `kuru --provider anthropic models`. A saved
choice for that provider also works. Give a concrete model ID for each
Messages part assignment or fallback entry. Kuru rejects `auto` there
before contacting the provider.

A new name requires `protocol` and `api_base` after layering. Named
Responses and Messages connections also need `api_key_env` or `api_key_pool`.
For Chat Completions omit both when the server needs no key. Kuru then sends
no authorization header. A configured key must be available before a request
can start.

Use `kuru --provider local --model MODEL_ID run hello` with a running
server and a model it already serves. The base URL is the prefix before
`/chat/completions`. You can choose a model by ID even if the server has no
`/models` listing. Kuru sends typed text and tools to this connection.
Use HTTPS for a remote service. Choose only a service you trust to receive
the conversation and authorized tool results. See [Chat Completions](/guide/authentication#use-a-chat-completions-server)
for tested protocol differences and limits.

The top-level model and effort are the session defaults. Use a variable
name in `api_key_env`. Kuru validates every section and reads credentials
only for selected connections.
`kuru --provider NAME auth` and `kuru --provider NAME doctor` check that
selection and report other configured providers as unchecked.

Repository changes to any part of the selected connection require workspace
review, even if a different layer supplied the rest. Automatic repository
endpoints must be literal. A managed constraint such as
`constraints.providers.studio.api_key_env = "STUDIO_KEY"` applies after
overrides. `kuru config` and `/config` redact sensitive query values. Keep
secrets out of URLs.

### Assign a provider to a part

To send Reality's work to `studio` in Freudian mode, add this table to
the example above. Replace the model and optional effort with values for
that provider.

```toml
[part_models.freudian.Reality]
provider = "studio"
model = "review-model"
effort = "medium"
```

Use a stable ID from `/parts` or a unique active name. An ID follows the
same part through retirement and restoration. A name follows its active
holder, including a part created by a dream. Use the exact ID for a
relationship. Unmatched settings stay inactive.

The usual file and override order applies. On a Codex session, a saved
Codex pair outranks user and shared project files. Local overrides,
`--config` and then `-c` take precedence over that saved pair. Within one
layer an exact ID wins over a name. For the same selector, `part_models`
wins over `codex_parts`. Mode declarations cannot assign providers.
Managed constraints still apply.

Review assignments in `/model @`. An assigned part uses that service for
drafts, consultations, replies, dreams and compaction. Other parts keep
their existing choices. A project-supplied assignment or connection
requires workspace review. Before a new recipient gets any work, the
local terminal asks whether to share this project's conversations and
memory. A decline stops the request. A headless invocation without
approval exits with status 3. The decision carries across sessions in
this project. Parent and personal memory retain separate approvals.

### Choose a fallback provider

If you want `lab` to answer when `studio` exhausts its retries, add this
at the top of the example, before the first table.

```toml
provider_chain = [
  { provider = "studio", model = "team-model" },
  { provider = "lab", model = "backup-model", effort = "medium" },
]
```

Use two or three entries in priority order. The first must match the
part's current provider and model. Include an effort in that entry to
require the same effort too. A part using another choice stays on that
choice. A higher-priority list replaces the entire chain.

A rate limit or a service rejection before acceptance can advance the
chain after the current service exhausts its retries and any reserve
keys. Kuru honors server delays and sends one inference request at most
nine times across all entries and keys. An interrupted stream, ambiguous
failure, terminal rejection or cancellation stops it. Tool results stay
with the issuing provider and key.

Review project changes to the chain under workspace trust. Confirm each
new destination in the terminal before sharing project information.
Declining ends the chain. The actor keeps a replacement for that turn,
then starts its next turn from the original choice. Check `/cost` for
the actual providers used. A chain cannot combine Codex and an OpenAI
API endpoint, including through another name or variable.

### Ordered API keys

To let one service try another key, replace its `api_key_env` with an ordered
list of two or three distinct variable names. For example, use this in the
`[providers.studio]` section above.

```toml
api_key_pool = ["STUDIO_PRIMARY", "STUDIO_RESERVE"]
```

A higher-priority list replaces the complete list. Remove any explicit
`api_key_env` for that connection from other layers too, including the
top-level setting for `responses`. The built-in `codex` login takes no pool.
An automatic project contribution requires review of the complete order
before Kuru accesses a key. Local readiness checks use the first name.

After the current key exhausts its retries on a qualifying rate limit or a
service rejection, Kuru can try the next key at the same destination.
One request can make up to three sends per key and nine across the pool.
A valid server delay still applies before switching. An actor keeps its
replacement for the turn. A tool result returns only to
the issuing key. A missing key, authentication failure, API quota or
billing limit, interrupted response or cancellation stops the request.
Only put keys in a pool when you authorize charges to each one.

Use [`kuru doctor`](/guide/troubleshooting) for a bounded local view of
configuration, workspace trust, separate authentication routes, project
memory, and the embedded engine. Add `--online` to list models with the
selected route and check for updates. A repository-selected provider
endpoint or key variable needs applicable workspace approval first. A
ChatGPT credential needing refresh stays unchanged. Neither mode repairs state.

The former `codex_command` setting has been removed. Delete it from existing
TOML, retain `provider = "codex"`, and run `kuru login` to establish Kuru's own
session. No external Codex executable or credential-store import is needed.

### Model assumptions

You can supply facts missing from a provider's catalog. Quote the exact model
ID when it contains punctuation. For the `studio` example above, add this
section to the same file.

```toml
[providers.studio.models."team-model"]
context_window_tokens = 65536
max_output_tokens = 8192
efforts = ["low", "high"]
tools = true

[providers.studio.models."team-model".prices]
input_per_million_usd = "1.25"
cached_input_per_million_usd = "0.10"
output_per_million_usd = "4"
```

The examples are assumptions. Kuru checks each fact against the selected
provider and exact model ID. A valid server report takes priority, followed
by a verified record for the same route, then the configured assumption.
A price schedule comes from one source. Omit `prices` to leave unresolved
rates unknown. `/cost` distinguishes configured and advertised estimates.

A section supports up to 256 model IDs of 1–256 bytes. Token limits are
1–2,000,000 and maximum output must fit the window. The optional effort list
can suggest 1–64 distinct names of up to 128 bytes each.
`tools = false` suppresses offers where tool support is unknown.
`tools = true` grants no permissions. A price table needs input and output
rates after merging. The cached input rate is optional. Use quoted
nonnegative decimals up to 32 characters in USD per million tokens. These
fields take literal values. Keep the active model and effort at the top level.

## Budgets and dreaming

| Key              | Meaning                                                        | Bounds                                    |
| ---------------- | -------------------------------------------------------------- | ----------------------------------------- |
| `max_rounds`     | Peer rounds per turn                                           | 1–64                                      |
| `max_tool_calls` | Tool-call budget per turn                                      | 1–1024                                    |
| `max_parallel`   | Peer, delegated worker and independent native-read concurrency | 1–64                                      |
| `max_parts`      | Active pool size limit                                         | Must fit built-in membership; at most 128 |
| `dream_every`    | Turns between periodic dreams                                  | `0` disables the periodic trigger         |
| `dream_on_exit`  | Consolidate at session end                                     | Boolean                                   |

`max_parallel` applies separately to each session, even on the same project.
Fresh permission or instruction decisions remain serial and do not become a
transferable grant for another call.

If a part or relationship worker crashes or stops making progress, Kuru
restores the worker for later requests with the same identity and private
history. Kuru never resends the interrupted request. Waiting for a permit or
a permission answer does not count as a stall.

The terminal shows the reason and replacement count. Each identity gets
three replacements while it remains in the running harness. A fourth loss
leaves that identity active but unavailable. Other peers can still answer.
Reopening Kuru starts fresh workers without changing membership.

`--no-dream` disables both automatic triggers for one invocation. Explicit dreams are separate. See [sessions and dreaming](/concepts/sessions).

### Worker handoffs

An [authored mode](./authored-modes) can keep tasks between parts
(`"parts"`, the default), turn off handoffs (`"none"`), or send tasks
to [temporary workers](./tools#temporary-workers) only (`"workers"`).
To mix both destinations, give each a positive integer weight.

```toml
[statements]
"work.handoffs" = { value = { mixed = { parts = 1, workers = 3 } } }
"work.workers" = { value = { depth = 2, fan_out = 1 } }
```

With ten tool calls, these weights allow up to three peer requests or
eight worker starts. Each share rounds up. All tools together still get
ten calls. The second line allows a worker to start one child and limits
each requester to one direct worker per turn. The defaults and maximums
are three levels and four direct workers per requester. Choose positive
values for both. These limits alone do not enable the tool.

## Tool permissions

Tools get `allow`, `ask`, or `deny` decisions from an ordered `[[permissions]]` array, evaluated after workspace trust and the built-in file-root checks.

```toml
[[permissions]]
action = "ask"
selector = { kind = "native", name = "file_write" }
path = "src/**"

[[permissions]]
action = "deny"
selector = { kind = "native", name = "shell" }

[[permissions]]
action = "ask"
selector = { kind = "mcp", alias = "local_service", tool = "write_document" }

[[permissions]]
action = "deny"
selector = { kind = "mcp_resource", alias = "local_service", uri = "manual://staff/*" }

[[permissions]]
action = "ask"
selector = { kind = "mcp_prompt", alias = "local_service", prompt = "review" }

[[permissions]]
action = "ask"
selector = { kind = "a2a", alias = "research_peer" }
```

Use this rule to block scheduled check-ins in a workspace, including a
conversation you previously opted in.

```toml
[[permissions]]
action = "deny"
selector = { kind = "checkin" }
```

Only the person's separate opt-in authorizes contact. It answers the
default `ask` for that destination. An `allow` rule cannot opt anyone in,
choose a destination or raise a cap. A scheduled turn cannot ask for
additional approvals, even if a terminal is attached.

Find an enabled server's `resources` and `prompts` under its alias in
`kuru tools` or `/tools`. Inspecting the listing never requests the bodies.
A resource rule compares the full URI as written. Only `*` is a wildcard,
matching any sequence including slashes. A question mark stays literal.
A prompt rule matches the exact listed name for all arguments.
Both use the same `deny`, `ask`, `allow` precedence and default to allow
after workspace trust. The server's `allow_tools` and `deny_tools` filters
apply only to tools.

Tools served by `kuru mcp serve` have their own `mcp_server` selector.
For example, `selector = { kind = "mcp_server", name = "pool_state" }`
controls public roster inspection. Use `name = "ask_pool"` in a separate
rule for journaled conversation turns. That grant can spend provider quota
and exercise independently allowed hooks and tools. Review the server
workspace for the same authority as `kuru run`.

Use `name = "remember"` to allow delivery of a private outside message
to one active part or relationship. The recipient controls its notes.
An unmatched inbound call asks. Without
a matching saved grant the client receives `permission_required`. An explicit
deny also removes the tool from discovery. The client’s name has no authority.

See [serving a pool](./mcp#serve-a-pool-over-stdio) for an example.

To select a tool from another MCP server, use `kind = "mcp"`. Copy
`mcp.alias` and `mcp.original_name` from `kuru tools` into the rule's
`alias` and `tool` fields.

Selectors name a native tool exactly (`file_read`, `image_read`, `file_list`, `grep`, `glob`, `lsp`, `file_write`, `file_delete`, `shell`, `shell_start`, `shell_poll`, `shell_kill`, `web_fetch`, `web_search`, `delegate`, `ask_user`), an MCP tool by its configuration alias and original server tool name, or an outbound A2A endpoint by its configuration alias — the same evaluator governs runtime `a2a_send`. `file_edit` has no separate selector; it is evaluated and pattern-matched under the `file_write` selector. Anchored, project-relative path patterns apply only to the native file tools; shell commands and MCP arguments have no pattern matching. Up to 128 rules are accepted; a pattern holds at most 512 Unicode characters, `*`/`?` match within one path segment, and a whole-segment `**` spans zero or more segments. Absolute paths, drive prefixes, backslashes, traversal, control characters, and `[`/`{` pattern syntax are rejected.

For [background commands](./tools#background-commands), `shell_start`
inherits the effective `shell` decision. A separate rule can tighten it.
The initiating part may poll and stop its command. A mode can permit
other active parts to read (`work.background_results`) or stop
(`work.background_takeover`) independently by selecting `active_peers`
instead of `initiator_only`. Rules on `shell_poll` and `shell_kill` still
apply. Denying `shell` blocks all three tools, even on a running job.
You can still use `/jobs stop ID` in the owning terminal.

Review each [hosted search](./tools#web-search) with `ask`. A session,
always or configured `allow` for `web_search` covers **any query**.
This selector takes no path and grants no `web_fetch` access.

`ask_user` is allowed by default. A `deny` rule withholds it. An `ask` rule presents just the question because the answer itself grants no permissions. Use this selector without a path.

`image_read` also checks matching `file_read` rules. Deny wins over ask and ask wins over allow. Restrict paths that contain private images because Kuru cannot redact pixels. A file approval leaves the separate trust check for nested instructions in place.

**Any matching `deny` wins, then `ask`, then `allow` — independent of rule order.** Only when no rule matches a call at all do the legacy `allow_write`/`allow_shell` booleans apply, and only to the tools they name: `file_write`/`file_delete` fall back to `allow_write`, `shell` falls back to `allow_shell`, and both `web_search` and `web_fetch` default to ask. Unmatched reads, listing, and configured MCP/A2A calls stay allowed regardless of those booleans.

> **Upgrade note.** An unset or false `allow_write` or `allow_shell` requests approval. In the terminal, [Auto](#automatic-review) can handle eligible default requests. An explicit `ask` rule keeps the decision with you when there is no applicable grant. For a hard block, add a `deny` rule. A direct CLI command with no applicable permission returns a structured refusal.

The TUI offers once, session, always, and deny for a prompted call, answered with 1–4 or Alt+1–4 (plain digits work in terminals that swallow the Alt modifier). Once covers only that exact invocation. Session lives in memory and ends with the process, including before `--resume`. Always is stored privately outside project memory, bound to the workspace's native identity and complete reviewed authority manifest, and is revoked with `/permissions`. A changed authority context invalidates stored always-grants. Explicit `deny` always wins over a saved grant, and closing or cancelling a prompt authorizes nothing.

### Automatic review

In an interactive session **Auto** is the default for your own text requests. For example, ask Kuru to fix a typo in `docs/setup.md`. If the proposed edit matches your request, Auto can approve that edit once. It gives the part no standing access to the file. A clear conflict can be denied. When the reviewer is uncertain, unavailable or takes over eight seconds, Kuru asks you.

Use **F5** and **Tab** to reach **Review**, or type `/permissions review`. Select a row with the arrows and press **Enter** to change it. Plain mode offers the same choices by number.

| Command                          | Effect                                                                                                                 |
| -------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| `/permissions explicit`          | Ask me about each unresolved action. Cancel an in-progress automatic review.                                           |
| `/permissions auto`              | Review eligible actions automatically.                                                                                 |
| `/permissions guidance`          | Edit one line of private instructions, up to 2,048 bytes. Save a blank line to clear it.                               |
| `/permissions reviewer provider` | Use the current provider, the default.                                                                                 |
| `/permissions reviewer jev`      | Review the data sharing notice and confirm to use TypeSafe's Jev with `TYPESAFE_API_KEY`.                              |
| `/permissions reviewer local`    | Use the local model, or review its download before switching.                                                          |
| `/permissions local`             | Install or manage the shared model.                                                                                    |
| `/permissions shell review`      | Review the risk and confirm automatic review of ordinary unrestricted commands until this session ends.                |
| `/permissions shell ask`         | Stop automatic review of unrestricted commands.                                                                        |
| `/permissions history`           | Inspect up to 32 recent outcomes, reasons, elapsed times and reported token counts. Delete clears this in-memory list. |

Kuru saves mode, reviewer and guidance privately on this machine for this checkout. When you change reviewers, Kuru uses the new reviewer for requests you submit afterward. If a queued request was submitted under a different reviewer, Kuru asks you about unresolved actions. Switching conversations clears the review history and resets host shell review to **Ask me**, even in the same terminal.

**Changing a request mid-turn.** Adding a message to the running turn cancels any automatic review in progress. So does answering or dismissing a part’s question. Kuru keeps the new text out of that turn’s permission review and asks you about unresolved actions for the rest of that turn, even if you withdraw the message. Use **F9** to queue a separate turn without interrupting the current review. Your next turn uses your saved settings.

Guidance such as “Ask me before editing generated files” helps the reviewer interpret the request. Use a permission rule for a requirement that must hold even if the reviewer makes a mistake.

**What the reviewer sees.** A review can send your current request, guidance, exact operation, target, arguments (including proposed file contents) and applicable shell privileges to the selected service. Keep secrets out of guidance. Kuru checks for sensitive data, rejects oversized inputs and leaves conversation history, private part memories and tool results out of the review prompt. The reviewer has no tools. Provider usage or charges may apply. The history shows review usage separately from the conversation estimate.

The official OpenAI API-key route uses Decisions. ChatGPT subscription access stays on the subscription. Other completion routes use an isolated request, preferring a listed small model on supported official routes and using the configured model on compatible endpoints. Where supported, a low-effort review can get one more pass for an ambiguous result. Kuru never switches to another service to recover a failed review.

**What still needs you.** Existing rules and applicable grants take priority in both modes. A matching `deny` blocks, an `allow` permits and an explicit `ask` without a grant goes to you. Only a default request for approval can go to Auto. Workspace trust, exceptions to a restricted shell profile, protected targets and recognized high-impact commands stay human decisions. The default unrestricted shell also asks unless you separately opt in for this session. A shell command runs with the selected profile's full privileges.

Automatic review only accompanies eligible foreground turns you submit locally. Guests, unattended work, direct tool commands, retries, images and expanded prompts have no automatic reviewer. Switching to Explicit leaves existing grants in place. Open the **Grants** tab to inspect or revoke them.

#### Optional local reviewer

On first use, Kuru offers a local reviewer without interrupting chat. You can ignore the offer and come back to it with `/permissions local`. You’ll see a new offer if Kuru changes the available model or tokenizer. Opening the panel makes no download.

Select **Review → Reviewer → Local** and confirm with **F2**, or use the numbered confirmation in plain mode. Kuru downloads about 435 MiB from Hugging Face, including [HuKoTuH’s 0.6B reviewer](https://huggingface.co/HuKoTuH/auto-mode-reviewer-0.6b) and the [Qwen3 tokenizer](https://huggingface.co/Qwen/Qwen3-0.6B). Kuru checks both files before installing them together. No separate model server or key is needed. Installation is shared within your private Kuru data directory. The reviewer choice applies to this checkout.

Local works with any chat provider. Permission review runs on your CPU. Your conversation still goes to the chat provider. Allow about 1.6 GB of working memory for the reviewer based on an Apple silicon measurement. After two minutes without a local review, Kuru unloads the model from RAM. The files stay on disk, so the next review loads them without another download.

The small model handles a narrow set of direct English requests, such as “Write Ready in CHANGELOG.md.” It can review simple documentation writes and a few inspection commands. Shell permissions still apply. Other requests go to you. If the download is canceled or the model is missing, busy, uncertain or damaged, Kuru asks you instead of sending the review to another service.

- Use `/permissions local cancel` to stop an active download. You can keep chatting during installation.
- Use `/permissions local reinstall` to confirm a fresh download and select Local here. During replacement, this terminal asks you about unresolved actions even if the old model is still loaded. Canceling keeps the previous installation.
- Use `/permissions local remove` to remove the shared model after confirmation. This leaves every checkout’s reviewer choice intact.
- Use `/permissions reviewer provider` to switch this checkout back to the current provider.

### Shell settings

The default is **unrestricted**. An approved shell command can read private
state and use the network. The [shell profiles](./tools#shell-profiles)
apply after ordinary tool permission checks. Repository settings require
workspace trust.

```toml
[shell]
profile = "read-only"
network = false
writable_directories = []
```

Use `--shell-profile` at launch or `/shell-profile` in an idle session.
On a host without enforcement, Kuru refuses restrictive requests.
Workspace review and `/shell-profile` list the network setting and the
extra write paths, including settings that would apply after a profile
change. The model’s shell description omits those paths.

`network` affects both restrictive profiles. `writable_directories` only
affects `workspace-write`. It accepts up to 16 distinct absolute local
directory paths up to 4096 bytes each. Avoid filesystem roots and
parent traversal. Managed settings can use the same `profile` under
`[defaults.shell]` and `[constraints.shell]` to lock it.

## Language servers

Code intelligence is off by default. Name an installed stdio command per language, then run `kuru trust status` to review it for the current checkout. A server can execute project code and runs with your process authority. Kuru never downloads or updates a server.

```toml
[lsp.rust]
command = "rust-analyzer"
extensions = ["rs"]

[lsp.typescript]
command = "typescript-language-server"
args = ["--stdio"]
extensions = ["ts", "tsx"]
```

The table name is the language ID. Use an executable path or command on PATH and optional arguments. Supply 1–64 extensions without a leading dot. Extensions are matched case-insensitively and each must belong to just one server. Kuru accepts at most 64 servers.

`kuru tools` reports a missing command. A server starts only on a permitted matching file. In this example, `typescript-language-server` serves direct queries and navigation but not [edit comparisons](./tools#language-queries), because it does not say which version of a file its diagnostics describe. See [language queries](./tools#language-queries) for examples and edit diagnostics.

## MCP and external agents

```toml
[mcp.local_service]
command = "/absolute/path/to/mcp-server"
args = ["--stdio"]
allow_tools = ["read_*", "search"]
deny_tools = ["*_secret"]

[mcp.remote_service]
url = "https://example.com/mcp"
header_env = { Authorization = "REMOTE_MCP_AUTH" }

[mcp.oauth_service]
url = "https://mcp.example.com/tools"

[mcp.oauth_service.oauth]
enabled = true
client_id = "kuru-native-client"
scopes = ["mcp.read", "mcp.write"]

[mcp.disabled_service]
enabled = false
command = "/absolute/path/to/disabled-server"

[external_agents]
research_peer = "https://example.com/a2a"

[external_agent_headers.research_peer]
Authorization = "KURU_RESEARCH_HEADER"
```

Optional `external_agent_headers` map header names to environment variables
for one configured alias. Use HTTPS or a literal loopback IP. A bearer
variable contains the complete `Bearer <token>` field value. Up to 32
references are allowed per alias. Each ASCII value is limited to 16 KiB and
the total, including names, to 64 KiB. Changes to references affect workspace
trust and saved permissions. Kuru selects streaming from the card and uses
the same URL and headers for task recovery and cancellation. See
[A2A](./a2a) for compatible cards, bounds and shutdown behavior.

MCP servers have exactly one transport: `command` or `url`. Stdio entries may have `args` and `env`; HTTP entries may not. HTTP `header_env` maps validated header names to environment-variable names, never literal values, and excludes protocol-owned headers. Resolved values are limited to 16 KiB each and 64 KiB across one server. Servers default enabled. A disabled alias performs no header resolution, spawn, connection, cache read, or route construction. `allow_tools` and `deny_tools` use bounded `*`/`?` patterns against original server names; deny wins and a nonempty allow list is selective. At most 64 MCP servers and 64 external agent endpoints are accepted. Endpoint URLs reject embedded credentials and fragments.

Kuru [detects the MCP revision](./mcp#supported-operations) automatically.
Leave `Mcp-Method`, `Mcp-Name`, `Mcp-Param-*`, `MCP-Protocol-Version` and
`Mcp-Session-Id` out of `header_env`. On `2026-07-28` Kuru sends per-request
metadata and builds any parameter headers from the live tool schema.

Kuru requests [tool progress](./mcp#tool-progress) automatically on both
transports. On handshake revisions a trusted server can request the [workspace root](./mcp#workspace-root)
during a call. A separate [request for input](./mcp#requests-for-input)
requires your explicit response even if the tool is allowed. On
`2026-07-28` you can also receive a question during a resource read or
prompt fetch. Sampling requests are always refused.

An enabled OAuth table requires an HTTPS HTTP transport. Choose one configured
`client_id`, one HTTPS `client_metadata_url` with a non-root document path, or an authorization server that
advertises dynamic registration. See [metadata clients](./mcp#client-metadata) for document and issuer requirements.
Kuru reserves `Last-Event-ID` for [resuming HTTP responses](./mcp#http-recovery).
`scopes` is a restrictive ceiling. Resource
challenges remain authoritative. OAuth cannot share an alias with
`Authorization` or `Proxy-Authorization` in `header_env`. Other validated
headers remain resource-only. Credentials are stored in Kuru's native secret
store and never in TOML, the workspace, catalog cache, status output, or a
plaintext fallback. Use `kuru mcp login|status|logout ALIAS`; see [MCP](./mcp)
for browser, device, refresh, and revocation behavior.

When a server reports [catalog changes](./mcp#catalog-changes), Kuru refreshes that alias before the next model request. The stateless revision uses subscriptions and checks explicit list lifetimes at each offer. If a live server rejects a refresh, its previous tools remain callable only on the same session with matching credentials, workspace and routes. Live discovery stores only bounded, versioned metadata in Kuru's owner-private data directory. A context-matching entry can be shown as stale after an offline restart, but stale metadata creates no route or permission. The binding includes the exact workspace authority, alias, endpoint, filters, header references, and resolved header context. A healthy server can replace malformed or mismatched records.

The example endpoints are placeholders. Choose trusted services and keep secrets out of shared configuration. [MCP](./mcp) and [A2A](./a2a) describe supported behavior and limitations.

## Storage and environment

| Variable or option            | Purpose                                                              |
| ----------------------------- | -------------------------------------------------------------------- |
| `XDG_CONFIG_HOME`             | User configuration base directory                                    |
| `XDG_DATA_HOME`               | User data base directory                                             |
| `APPDATA`, `LOCALAPPDATA`     | Windows configuration and data defaults when XDG overrides are unset |
| `USERPROFILE`                 | Windows fallback for `AppData\Roaming` and `AppData\Local`           |
| `KURU_DATA_DIR`, `--data-dir` | Separate Kuru storage directory                                      |
| `KURU_REDUCED_MOTION=1`       | Static TUI ornament; operation indicators remain live                |
| `KURU_A2A_TOKEN`              | Default bearer-token variable for `serve`                            |
| `KURU_INSTALL_DIR`            | Destination for direct or source installation                        |
| `KURU_RELEASE_BASE`           | Version directory for the release installer                          |

When no XDG data directory is set, the default is `~/.local/share/kuru` on macOS/Linux or `$env:LOCALAPPDATA\kuru` on Windows. If Windows application-data variables are unset, `USERPROFILE` supplies `AppData\Roaming` for configuration and `AppData\Local` for data. Each project has a Dolt database under `memory/<project-hash>/`. `--data-dir` and `KURU_DATA_DIR` may be relative and resolve from the invocation directory. The current directory or the directory selected with `-C` is the workspace. Built-in file tools and automatic configuration and prompt discovery exclude the data directory. [Memory](../concepts/memory) describes project scope and access boundaries.

Windows memory and engine caches require local volumes with persistent ACLs. UNC shares and device paths are not supported state locations.

```toml
[memory]
offline = false
startup_timeout_secs = 30
# seal_new = true  # User configuration file only
# cache_dir = "/absolute/path/to/dolt-cache"
# dolt_binary = "/absolute/path/to/dolt"
```

Only the user configuration file can set `memory.seal_new` (default
`false`). It covers each new project, including legacy SQLite imports.
The first use requires a native keychain and a terminal to save the
recovery key. Managed policy, repository and local files, `--config`
and `-c` cannot set either value. A settings change never converts an
existing store or changes the format of a restored native backup.
See [sealing and recovery](../concepts/memory#seal-project-memory).

The project memory service shuts down as soon as all clients have disconnected and accepted work has finished. Existing configurations may keep `memory.service_idle_timeout_secs` (integer 0–300, default 30). Kuru validates the key for compatibility and ignores its value.

Kuru includes its pinned full-Dolt engine and licenses. First memory use extracts them locally into `tools/dolt` inside the data directory, or the configured `cache_dir`; an empty cache works offline. Existing caches are verified, and corrupt entries fail without automatic repair. The engine cache also holds the store template new projects are created from; data directories that share a `cache_dir` share it, and with `dolt_binary` set new projects are built without it (see [memory](../concepts/memory)).

`offline` remains accepted for compatibility; bundled engine provisioning never uses HTTP. `cache_dir` and `dolt_binary` must be absolute native paths and are not resolved relative to a configuration file. `dolt_binary` is an optional development override and must report the supported exact version.

The startup timeout is 1–300 seconds (default 30). A command that starts a
project's memory service keeps waiting as long as the service makes progress.
The first interval starts at spawn. Each new stage, each 8 MiB extracted or
verified and each completed migration step starts a fresh interval. Engine
startup follows the same rule. Progress includes acquiring the lifecycle
lease, preparing the store, completing database setup steps and authenticating
the opening connections. Waiting for a lock, retrying a connection or hearing
from a server that owns another directory never extends the wait.

If the wait fails, each of the four errors names the last stage reported,
the progress count and the time since the last progress.

| Error                                            | When                                                                                                                                                                                                          |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `memory service readiness deadline exceeded`     | The timeout passed with no progress. It also reports how the wait was split: election, owner probe, spawn and readiness polling in milliseconds, the number of readiness polls, and what the last poll found. |
| `memory service exited before readiness`         | At once when the service exited, with its exit status.                                                                                                                                                        |
| `memory service ended its open before readiness` | At once when the service ended its open without serving the command and without recording why.                                                                                                                |
| `memory service open failed before readiness`    | At once when the service reported that its open, or its startup after opening the database, failed, followed by the reason it recorded.                                                                       |

A command gets one startup interval to become the project's starter. Once
it wins election it gets a fresh interval to wait for a previous service
to release ownership. Inspection also gets one fresh interval when it
first checks the owner lock. Repeated checks never extend the wait. If two
commands start a cold project together, only the starter can rely on the
new service's progress. The second command can still fail with
`memory service election deadline exceeded`.
Provider network access is independent of these memory settings.

While a command opens memory, it shows one plain sentence on standard error about
what Kuru is doing. On a terminal the sentence is rewritten in place and erased
when memory is ready; otherwise each new sentence remains as its own line. An
interactive session whose standard error is redirected shows the sentence on its
terminal standard output instead, erased before the interface opens. It does not
estimate duration or establish success, and it never alters command output,
including JSON. See [how memory works](/concepts/memory) for the sentences.

## Personal update notice

Update notices are off by default. Enable them in your user config, your
untracked `.kuru/config.local.toml`, an explicit `--config` file, or with
`-c update.notice=true`:

```toml
[update]
notice = true
```

Automatic ancestor `.kuru/config.toml` files are repository-origin configuration
and cannot enable this personal network preference, even after workspace trust
or when a later override disables it. The existing project-local tracking check
keeps `.kuru/config.local.toml` personal; a tracked local file is rejected.
Managed constraints may lock `update.notice = false`; conflicting personal
values are rejected under the normal managed-policy rules.

Automatic notices require interactive mode with terminal stderr.
Kuru makes a bounded HTTPS GET to
`https://github.com/replygirl/kuru/releases/latest/download/SHA256SUMS`, with the
fixed `kuru-update-notice` user agent and no account, project, provider,
authentication or telemetry data. HTTPS redirects and system proxy settings
are honored; GitHub and the proxy can observe the connecting IP address.
The request stops after five seconds without a read. The manifest is limited to 64 KiB.

A private `<data-directory>/update/notice.json` stores only bounded version,
time and fixed outcome facts. Both successful and failed checks are cached for
24 hours; a running-version change, invalid cache or future clock skew makes the
check due again. Cache read and network work run independently of terminal
input. Startup and exit never wait for a network response. After terminal
restoration, one completed advisory may appear on stderr; unfinished checks are
cancelled. An already completed check may finish its short checked cache
publication across an exit race; exit does not wait for it. The hint uses mise
or Homebrew when they own the installation.

Notices never install, download a candidate, invoke a provider or change memory.
They are suppressed for headless `run`, pure inspection, fixed account commands,
`update`, `serve` and internal modes, and when stderr is not a terminal.

`kuru doctor --online` explicitly requests the same manifest regardless of
the automatic notice preference and leaves the cache untouched. It also
requests the selected provider's model catalog when credentials and
applicable workspace approval are present. Plain `kuru doctor` stays offline.

## Plain terminal

Use `kuru --plain` to read [interactive chat in scrollback](commands.md#accessibility).
The flag takes precedence over `KURU_PLAIN` (`1` enables, `0` disables).
With neither, Kuru reads `plain = true` or `plain = false` under `[ui]` in
your **personal** `config.toml`. The default is false. Restart Kuru to
change the presentation. Project, managed and `--config` files cannot
choose it. For a one-time override use the flag or the environment variable.

Plain mode leaves the window title alone. Focus-aware notifications use the
same settings in both presentations.

## Terminal notifications and titles

After your terminal reports losing focus, Kuru signals when a new turn
finishes successfully or stops for permission or workspace instruction
review. A review and the later answer are separate events. Returning to Kuru
silences future signals until you leave again. If focus events never reach
Kuru, it stays quiet. Failed or cancelled turns and stored replies from
`/retry` stay quiet too.

Choose a setting in your user configuration. For example, add
`notifications = "bell"` under `[ui]` to keep just the bell.

| Value               | What the terminal receives                                                                  |
| ------------------- | ------------------------------------------------------------------------------------------- |
| `desktop` (default) | A bell and, on recognized terminals, a desktop notification request reading “Kuru is ready” |
| `bell`              | Only the terminal bell                                                                      |
| `off`               | Neither signal                                                                              |

The message is fixed. It contains no conversation, tool, file or session
details. On Unix, Kuru recognizes kitty, Ghostty, iTerm2 and WezTerm from
the terminal type or program. Unknown terminals and native Windows consoles
use the bell alone. Your terminal and desktop settings determine whether
you hear a sound or see a popup.

In tmux, focus reports require `focus-events`. Kuru can wrap the desktop
request for a recognized outer terminal. Forwarding also depends on the
tmux [passthrough setting](https://github.com/tmux/tmux/wiki/FAQ). Kuru
leaves your multiplexer settings alone. Screen and Zellij use only the bell.

Titles are independent. On direct Unix terminals advertising `xterm`,
`xterm-256color`, `xterm-kitty`, `xterm-ghostty`, `alacritty` or
`alacritty-direct`, Kuru saves and restores the title on the terminal stack.
On Windows it uses the native console title if it can retain the original.
The temporary title reads `Kuru |` followed by a short, sanitized session
ID. Other terminals keep their existing titles. Headless `kuru run`
sends no title or notification.

## Terminal presentation

Use `ui.theme` to choose `dark` (the default), `light`,
`high-contrast-dark`, `high-contrast-light`, `ember` (warm tones on a
dark background) or `auto`. All five fixed themes include truecolor,
256-color and 16-color palettes. Presentation settings grant no workspace
authority and leave provider selection unchanged.

`auto` opens in dark colors. After the first frame an interactive Unix
terminal in the xterm, screen or tmux family receives one OSC 11 background
query. A light reply switches the palette to `light`. There is no startup
wait. A terminal or multiplexer that omits the reply keeps the dark palette.
Windows uses the original console background when available. Noninteractive
commands use the dark fallback for `auto` and send no query.

Press F1 or enter `/theme` to preview choices, even during a turn. Type a
filter, move with the arrow keys, press Enter to apply the highlight or
Escape to restore your colors. `/theme ember` applies Ember directly.
Changes last for this run. A managed `ui.theme` constraint locks selection.

```toml
[ui]
theme = "light"

[ui.palette]
accent = "#0F766E"
error = "#B91C1C"
keyword = "#6D28D9"
```

For a personal theme, create `themes/paper.toml` beside your user
`config.toml`, for example `~/.config/kuru/themes/paper.toml` on Linux.
Set `ui.theme = "paper"` in your configuration or enter `/theme paper`.

```toml
base = "light"

[palette]
background = "#E2EDE8"
accent = "#134E4A"
keyword = "#6B21A8"
```

The optional `base` selects a fixed built-in palette and defaults to `dark`.
Inline `ui.palette` values take precedence over the theme file. Theme names
start with a lowercase ASCII letter and may contain up to 48 lowercase ASCII
letters, digits, hyphens or underscores. Built-in names are reserved.

Kuru reads each `NAME.toml` once at startup, up to 16 KiB per file. A
folder with more than 64 entries disables user themes for that run. Use ordinary UTF-8 files. Links, workspace
files and private state are excluded. An invalid file is omitted from the
picker. Select its name directly to see the file and failing entry. Restart
after editing. The configuration schema checks name syntax and Kuru checks
that the selected name is installed.

Palette overrides accept `#RRGGBB` values for `background`, `surface`, `raised`,
`border`, `text`, `muted`, `accent`, `secondary`, `warning`, `info`, `error`,
`scene_ghost`, and `scene_trace`. Unknown roles and malformed values are rejected.
These leaves follow normal configuration precedence and managed constraints.

[Labelled code fences](/guide/everyday-use#read-formatted-conversations) also accept the
following optional token overrides. Each inherits the resolved role shown
here, including any override of that role.

| Token role               | Inherits from |
| ------------------------ | ------------- |
| `comment`, `punctuation` | `muted`       |
| `keyword`                | `secondary`   |
| `string`                 | `accent`      |
| `number`                 | `warning`     |
| `type`, `function`       | `info`        |
| `variable`               | `text`        |
| `operator`               | `error`       |

If a token and the raised code background would be identical at the terminal's
color depth, Kuru uses a visible fallback foreground for that token.

Supported labels include Rust, Python, JavaScript, TypeScript, JSX, TSX, Go,
Java, Kotlin, Swift, C, C++, C#, Ruby, PHP, SQL, shell, PowerShell, JSON, YAML,
TOML, HTML, XML, CSS, Markdown, Dockerfile, Makefile and diff. Labels such as
`rs`, `py`, `ts`, `sh` and `yml` also work. A draft can use an open fence while
the label remains visible in the retained source. Missing or unknown labels,
unclosed settled blocks and blocks exceeding 64 KiB or 4 KiB per line use
the plain code style.

A nonempty `NO_COLOR` disables color regardless of theme. Otherwise Kuru uses
truecolor when advertised by `COLORTERM`, 256 colors for a compatible `TERM`,
classic 16 colors for known basic ANSI terminals, and plain presentation for
unknown or limited terminals. Windows interactive mode uses its existing native
console setup. Human command statuses use color only on their own capable terminal
stream; Windows additionally requires that stream's VT output already be enabled.
Redirected output and JSON/JSONL retain their plain serialized bytes. Permission,
error, and activity labels retain their textual meaning at every color depth.
