# Configuration

For a first conversation, [connect a provider](https://replygirl.github.io/kuru/guide/first-conversation#connect-a-provider).
No file is required for ChatGPT. To [save your defaults](https://replygirl.github.io/kuru/reference/configuration#save-your-defaults),
choose a configuration file for the active user (`kuru profiles` shows the
directory), a shared project (`.kuru/config.toml`), or this checkout only
(`.kuru/config.local.toml`, untracked). Set `provider` and `model` in TOML.
`kuru config set` writes mode, model or effort to the local file by default,
or to the project file with `--project`.

Kuru uses typed TOML. Layers merge in this order: built-in defaults, externally
provisioned managed defaults, user defaults, ancestor `.kuru/config.toml` files
from outermost to innermost directory, remembered interactive choices for the
project, `.kuru/config.local.toml` at the exact project root, an explicit
`--config` file, repeatable `-c key=value` values, and dedicated CLI flags.
Later values win; tables merge recursively and arrays
replace. Unknown keys, invalid types, unsupported provider names and invalid
bounds fail with context. Each configuration file is bounded to 256 KiB and the
combined input to 1 MiB.

The published `apps/kuru-docs/public/configuration.v1.schema.json` describes the
JSON-equivalent structure for editor and tooling support. Kuru's TOML parser and
native semantic validation remain authoritative, especially for URL and
cross-field restrictions. Unknown keys are rejected: a configuration that needs
a new key requires a newer Kuru version and never silently changes authority.

Use `kuru config` and `kuru --help` to inspect configured options and CLI overrides.
`kuru config` redacts MCP environment values and deliberately omits saved project
mode, model and effort preferences so inspection never starts or provisions
memory. It prints an omission notice on stderr. User defaults are read from
`$XDG_CONFIG_HOME/kuru/config.toml` when set. Otherwise, Kuru uses
`~/.config/kuru/config.toml` on macOS/Linux or
`$env:APPDATA\kuru\config.toml` on Windows. Windows also falls back to
`$env:USERPROFILE\AppData\Roaming` when `APPDATA` is unset. `--config` selects an
explicit local layer. `-c` accepts TOML values such as `-c max_rounds=4` or
`-c memory.offline=true`; unknown keys and incorrect types are errors. Dedicated
CLI flags take final precedence over `-c` and file values.

Kuru chooses [one local user](usage.md#choose-a-local-user) before reading
any file layer. The original paths above apply to `default`. A named user
such as `robin` adds `kuru.ids/u-robin` below both Kuru directories, so user
settings for Robin are under `kuru.ids/u-robin/config.toml`. The selection
file lives at `kuru.ids/selection/active` under the original configuration
directory. Keep `--data-dir` and `KURU_DATA_DIR` at the shared base and
use a separate file outside the profile directories for `--config`. The
original `default` settings can be hard-linked to an ordinary dotfile.
They cannot alias a named user's settings. Named settings and explicit
`--config` files require one hard link. Managed policy, workspace files and environment
variables can be shared by users. A repository cannot set the selector.

Kuru automatically reads `.kuru/config.local.toml` only from the canonical `-C`
directory. It must be a checked regular file and, inside a Git worktree, absent
from Git's index. A tracked local file is rejected. If Git cannot establish its
untracked status, use `--config PATH` explicitly; normal operation does not
require Git when this optional file is absent. Local values are user authority
outside the repository trust manifest, but they do not approve remaining
repository-supplied tool, provider or instruction authority.

An administrator or launcher may set `KURU_MANAGED_CONFIG` to an absolute TOML
path outside the workspace. Its `[defaults]` table uses ordinary configuration
keys at the lowest file precedence. Its `[constraints]` table locks supported
configuration values exactly, after all saved choices and overrides. Arrays
such as `permissions` and each named MCP server table lock as a whole;
external-agent endpoints lock by alias and allow other aliases. An empty
managed table locks that table as empty. A conflict
fails before the affected provider or tool activates; Kuru never substitutes a
different value silently. For example:

```toml
[defaults]
max_rounds = 4
[constraints]
allow_shell = false
max_tool_calls = 12
permissions = []
```

The managed document shape is published at
`configuration.v1.schema.json#/$defs/managed`. Native parsing and semantic
validation remain authoritative.

While a command opens memory, Kuru shows one plain sentence on standard error
about what it is doing. On a terminal it is rewritten in place and erased when
memory is ready; otherwise each new sentence remains as its own line. An
interactive session whose standard error is redirected shows the sentence on its
terminal standard output instead, erased before the interface opens. JSON and
other command results remain on standard output and never receive it. See
[project memory](memory.md) for the sentences and when each appears.

## Standing instructions

Put your own instructions in `AGENTS.md` alongside the user defaults above.
For example, if `XDG_CONFIG_HOME` is set, use
`$XDG_CONFIG_HOME/kuru/AGENTS.md`. The project and `--config` cannot redirect
this location. A useful instruction might be “Explain the tradeoff before
suggesting a new dependency.”

Kuru captures up to 256 KiB of UTF-8 text once at launch. Every actor sees it
in a separate user section before project instructions, including in
`kuru run`. More local project instructions take precedence when they conflict.
Your conversation takes precedence over both. Later edits take effect at the
next launch. This file has its own size budget, treats `@file.md` as text and
grants no permissions. Changing it leaves existing workspace approvals valid.

You can link the file to a checked regular file outside the project and
Kuru’s private state. Kuru reports and omits an unsafe, invalid or oversized
file in full. If the user directory overlaps the checkout or its origin
cannot be verified, Kuru reports that it has omitted the affected user
sources, including skills and custom commands. Built-in file tools cannot
write inside a user configuration directory located in the project. Shell
commands have separate process authority.

## Project instructions

Every ancestor directory through the project root can provide `AGENTS.md` and
`CLAUDE.md` instructions. Kuru reads outermost directories first, then the
project root; within one directory it reads `AGENTS.md` before `CLAUDE.md`.
A standalone line such as `@docs/rules.md` imports a relative Markdown file at
that position. The import must stay within the directory tree of its original
top-level instruction file. Checked file opens reject links and path escapes.
Each physical file is included once, so a sibling `CLAUDE.md` containing
`@AGENTS.md` does not duplicate the `AGENTS.md` text. Import directives inside
fenced code remain literal. Missing or invalid imports stop instruction capture
with a bounded source error.

Each file can contribute at most 256 KiB, with 1 MiB of captured instruction
content in total, at most 128 checked source paths and eight import edges. A
source or branch over these caps is omitted whole; Kuru reports the omission
before inference and in the effective prompt while retaining other usable
instructions. It does not silently truncate a source. The reviewed snapshot
owns the exact active bytes and file/directory identities later placed in
prompts, so Kuru does not reopen those paths after approval. During an actor
turn, a checked file tool can also discover instructions in its authorized
path's nested directories. Kuru composes those sources in the same stable
outermost-to-most-local order and reviews the new complete manifest before
exposing the file result or changing it. A denied file path never activates
its instructions; direct `kuru tool` commands do not inject actor instructions.
For grep and glob, review covers only the bounded, individually authorized
candidate files, not the requested search root or denied siblings.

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

| Setting | Receiver and visibility |
| --- | --- |
| `model` and `effort`, including in `provider_chain`, `part_models`, `codex_parts` and `codex_deliberation` | The provider, status, history and usage records can see the effective choices. Use nonsecret values. |
| `api_base` for an API connection, MCP `url`, `external_agents.NAME` | The corresponding HTTP client sends requests to that address. The provider approval identifies the effective origin and a digest. Use a public origin and keep credentials out of URLs. |
| `memory.dolt_binary`, `memory.cache_dir` | Use nonsecret absolute paths. The private service and operating system see them. Recovery instructions and private cleanup diagnostics can identify retained files inside the engine cache. |
| `command` and `args` in hooks, MCP and language servers | The selected child receives the executable and argument vector. Process listings and the child's own output may reveal them. |
| `mcp.NAME.env.KEY` | That child receives the value in its environment. Existing inspection redaction still applies. |
| MCP OAuth `client_id` or `client_metadata_url` | The authorization service receives this public client identity. Use `client_secret_env` for a secret. |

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

Kuru discovers skill metadata in `.agents/skills/NAME/SKILL.md` under the
project and `skills/NAME/SKILL.md` under Kuru's user configuration directory.
Each file starts with YAML `name` and `description` between `---` lines. Names
use lowercase ASCII letters, digits and single interior hyphens and must match
the directory. Startup reads only the checked frontmatter, then lists effective
names and descriptions in the actor prompt. A project skill takes precedence
over a user skill of the same name. The actor's fixed `skill_load` tool can
select one catalog name and optionally one direct `references/FILE.md` beneath
that skill. Selection captures the full body and requested reference before
exposing either. It never runs files under `scripts/`; `allowed-tools` and
other skill prose do not grant file, shell, MCP or network permission.

Project skill metadata is part of the base workspace manifest. Selecting its
body or reference extends the complete path-qualified manifest and uses the
same once/persist/deny review as nested instructions. A denied selection returns
no skill text. A headless selection without an existing matching grant or
`--trust-workspace-once` returns a trust-required result. The reviewed bytes
remain fixed for the current invocation; later launches recapture changed
sources. User-configuration skills are caller inputs outside repository trust
but follow the same checked file and size rules.

Custom terminal prompt commands live at `.kuru/commands/NAME.md` in the project
or `commands/NAME.md` under Kuru's user configuration directory. They use the
same frontmatter fields followed by nonempty Markdown prompt text. Built-ins
win name collisions, then project commands, then user commands. Effective
project command files join the base manifest; unapproved project names do not
enter `/help` or Tab completion. A custom command expands to a normal user
turn with optional literal arguments, without process execution or extra tool
authority.

Discovery checks at most 256 directory entries and keeps at most 64 effective
skills and 64 commands. Skill frontmatter is limited to 8 KiB per file and
64 KiB total; command files are limited to 64 KiB each and 256 KiB total.
Selected skill bodies and direct references are limited to 256 KiB per file,
128 sources and 1 MiB across the active selection. Invalid, linked, escaping
or over-limit sources are omitted from discovery or rejected at selection with
a bounded notice or tool error; Kuru never presents a partial selected body.

## Conversation profiles

Put a UTF-8 Markdown file at `profiles/NAME.md` under Kuru's user
configuration directory or at `.kuru/profiles/NAME.md` in the project.
For example, you can write `brief.md` like this.

```markdown
---
name: brief
description: Give short answers
---
Lead with the conclusion. Use short paragraphs.
```

The name must match the stem. Use at most 64 lowercase ASCII letters,
digits and single interior hyphens. `default` is reserved. The description
must contain 1–1024 printable characters and the body needs actual text.
Kuru checks at most 256 entries per directory and keeps up to 64 effective
profiles, with an 8 KiB file limit including frontmatter and 256 KiB total.
Linked, malformed and oversized entries are omitted with a bounded notice.

Project definitions take precedence over personal ones and join the base
[workspace trust](#workspace-trust) manifest. Trust allows selection.
Only `/profile NAME` changes the active wording. The checked file contents
stay fixed for the launch. The session and project preferences store the
name and a fingerprint of the trimmed instructions and source kind. If the
text or source kind changes, select it again after review or use
`/profile default`. A profile can neither authorize tools nor change
what memory a part can read.

## Saving choices in a file

To pin one setting for this checkout, run `kuru config set` under its
project root, or select the directory with `-C`.

```sh
kuru config set mode jungian --project
kuru config set model custom-model
kuru config set effort --default
```

The default target, also selected by `--local`, is the untracked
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

For [authored modes](../apps/kuru-docs/reference/authored-modes.md), use an
exact `@ID` in `mode`, `--mode` or `/mode`. User definitions are captured
under the user configuration directory's `kuru/modes`. The project's
`.kuru/modes` files join the workspace manifest before use. A saved session
always keeps its mode ID. Inspect the reviewed catalog and diagnostics with
`kuru modes`, or request its resolved policy with `kuru modes @ID`.

A [combination](../apps/kuru-docs/reference/authored-modes.md#combine-modes)
is another file with its own ID and two to eight `[[composition.members]]`.
Supply every axis and name the governing member in `[composition.governs]`
where choices overlap. A member contributing roles must declare whether to
share its standalone membership and private storage (`existing`) or use
the combination's separate storage (`own`). Kuru refuses ambiguous policy,
missing members and partial modes selected alone. A resumed combination
requires the original resolved declaration.

Mode, model and effort choices made in the terminal with F2/F3/F4 or the matching
slash commands are saved immediately. Relaunching from the same canonical directory
and data store restores those choices in a new conversation. A symlink to that
directory shares its choices; another directory has its own. Kuru keeps these
preferences in its private Dolt store. Only an explicit `/config set` writes a configuration file.
Persistence failures are reported before a new choice becomes active.

Models and efforts are remembered together for each provider. `/model` selects the
new model's advertised default effort, and `/effort default` explicitly clears a
previously configured effort. An explicit `--model` or `--config` model that differs
from the remembered model uses the invocation's file effort or provider default;
it does not inherit the previous model's remembered effort. Explicit `--effort`
still takes precedence. Flags and `--config` overrides apply to that invocation
without replacing saved choices. Interactive changes during that invocation are
saved normally.

`--resume SESSION` restores that conversation's framework, including when a mode
was supplied for the invocation; it does not change the remembered framework for
future fresh conversations. Session history is only resumed when requested.

### Codex choices by part

On the `codex` route you can set a model and optional effort for a particular
part of a mode. Replace the values below with entries from `kuru models`.

```toml
[codex_parts.freudian.Reality]
model = "model-id"
effort = "medium"
```

Use the exact stable ID from `/parts` to follow a part through retirement
and restoration, or its unique active name to follow whoever holds that name
in this mode. Names match without ASCII case distinctions. Quote TOML keys
with punctuation or spaces. Relationships have their own IDs. Kuru reports
unmatched selectors when the mode opens and leaves them inactive. New dreams
cannot imitate retired parts. In older rosters with reused names, a saved
choice still belongs only to the original ID.

Part choices follow the layer order above. Within one layer an exact ID wins
over a name. Interactive choices bind the mode and stable ID, after shared
project files and before local or explicit overrides. File entries stay in the
file when you clear a saved pair. Overriding just the effort keeps the saved
model. Managed model and effort constraints apply to every part, including
relationships and choices supplied by a mode.

For a Codex part, `model = "auto"` in a file follows the resolved project
model. `/model @Reality auto` saves the current project model ID. Choose a
project model first if the project has no resolved model yet.

Your pair takes priority over any pair declared by the mode. The six
built-in modes declare none. Otherwise the project choice applies, with
one optional exception during deliberation.

### Codex deliberation tier

To try a lower-cost model for drafts and explicit peer tasks, add a separate
table. Replace the example values with a pair from `kuru models`.

```toml
[codex_deliberation]
model = "draft-model-id"
effort = "low"
```

Kuru uses this model and optional effort only for parts without a personal
or mode pair. Omit `effort` to use the provider default for this model.
The tier respects managed limits. Speaking, advisory consultation, dreaming
and compaction retain the ordinary choice, even when a draft triggers
compaction. API-key access ignores both `codex_parts` and `codex_deliberation`.

The mode decides who drafts. The tier changes only how those calls are
served. Parts using the same model and effort may reuse a common prompt
prefix. Changing either value separates cache keys, including between a
draft and the reply. A different window may also trigger extra compaction.
Compare the observed cached input and estimates in
[`/cost`](usage.md#usage-and-context) before assuming savings.

## Default settings

The example shows the default scalar values.

```toml
mode = "ifs"
provider = "codex"
model = "auto"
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

`mode` accepts `ifs`, `polyvagal`, `freudian`, `jungian`, `transactional`,
`dialogical` or an available `@ID`. `provider` accepts `codex`, `responses`,
`anthropic`, `demo` or a [configured name](#named-providers). The optional `effort` field is a provider-advertised
string, such as `effort = "high"`. Models and effort levels vary by account and
provider; consult `kuru models` instead of relying on a hardcoded list.
`model = "auto"` uses provider selection where supported. Messages requires a model ID. Kuru preserves newly advertised effort
strings. The API key itself never belongs in configuration.

For Responses requests, an explicit effort other than `none` also requests
provider-authored reasoning summaries with `summary = "auto"`. Automatic native
model selection uses the advertised default effort when available. Explicit
models without an effort keep the provider default without requesting summaries;
`none` remains effort-only. Summaries are optional provider output, not raw
reasoning or a guarantee from positive reasoning-token usage. Selected-facing
summary previews clear at settlement; stored summaries remain producer-private
and are excluded from public replay and new-session prompts.

## Context budget

Kuru estimates each provider request after its native continuation and tool
results have been assembled. The estimate includes instructions, tool schemas,
current input, history and private continuation. For catalogued GPT-5.6 models
on the official OpenAI Responses and ChatGPT subscription routes, Kuru counts
the final serialized request locally with the embedded `o200k_base` tokenizer
and adds an allowance for provider structure. This remains an estimate: the
provider's token accounting can differ from local JSON tokenization. Unknown
models and custom Responses endpoints retain the historical bytes/2 heuristic
plus a small structural allowance. For a mapped route with native tool
continuation, Kuru tokenizes the visible serialized body and uses that same
byte heuristic for only the saved native output items. This mixed method
retains every pending item in the request. All methods are labelled estimates,
not guaranteed upper bounds. The offline demo retains its earlier bytes/2
estimate.
Sizing makes no extra provider request and does not imply a cache hit. The
status display names the estimate method.

Kuru uses a validated advertised window, a verified window for the same
route or a [per-model assumption](#model-assumptions), in that order.
Otherwise the window defaults to a labelled 128,000-token assumption. You
can configure that general fallback and the output reserve.

```toml
assumed_context_window_tokens = 128000
context_output_reserve_tokens = 8192
context_compaction_threshold_percent = 75
context_compaction_output_reserve_tokens = 1024
```

Both optional settings accept 1–2,000,000 tokens. The window setting is a fallback
for missing metadata. Without an output-reserve override, Kuru reserves the
smallest of 8,192 tokens, the model's reported output limit, and a quarter of the
window, with a minimum of one token. A configured reserve is never silently
reduced to fit the window.

The compaction threshold accepts 50–95 percent and defaults to 75. Kuru
compares it with the full policy-admitted request before optional history rows
are omitted for fit. The compaction output reserve accepts 1–2,000,000 tokens
and is separate from the ordinary answer reserve; if it exceeds the effective
model window, compaction refuses before inference. A compaction request is
accounted provider work. It retains every original history row and publishes a
rolling summary only after its exact source revision and cursor still match.

Each accepted automatic compaction shows a context-maintenance notice in the
TUI, or on stderr for `kuru run`, identifying the actor, covered source range
and summary identity. `/compact` reports the same checkpoint information for
manual maintenance. Notices contain no private summary or history text; original
records remain stored. A checkpoint accepted before cancellation still produces
its notice. Candidate notices identify candidate work and do not imply promotion.
Ctrl-C in `kuru run` cancels and settles the active operation before memory cleanup;
confirmed compaction notices still reach stderr without a partial answer on stdout.

After at most one eligible compaction attempt, older optional cross-session
summaries and history can still be omitted as complete records to fit a request;
the interface reports each actual omission count. The current session's rolling
summary stays mandatory because its raw suffix begins after that summary's exact
cursor. Shared summaries are admitted only for the same actor through the mode's
own-history visibility and memory namespace; another session's raw rows and
producer-private reasoning records are never projected through this path. Stored
memory and conversations remain intact. Current input, required tool receipts
and a live tool continuation stay together. If mandatory material plus the
reserve cannot fit, the request fails before inference is sent. Once the
ordinary request fits, Kuru can add [saved reasoning](protocols.md#saved-reasoning)
for the selected history. Each complete group has to fit both the remaining
model window and the transport byte limits.

## Lifecycle hooks

Lifecycle hooks are ordered one-shot commands around admitted actor work. All
five events apply to `run`, `serve`, and interactive conversations. A standalone
`dream` has provider `dream_suggest` tool calls, so only `pre_tool` and
`post_tool` apply there; it has no user turn or selected speaker. They do not run
for configuration or tool inspection, and a direct `kuru tool` remains an
explicit user-authorized one-shot operation. Hooks are not a universal shell
policy or a generic plugin system.

```toml
[hooks]
max_invocations = 256
max_total_ms = 120000
max_annotation_bytes = 262144

[[hooks.pre_turn]]
command = "/usr/local/bin/check-turn"
args = ["--project", "kuru"]
timeout_ms = 5000
max_output_bytes = 65536

[[hooks.pre_tool]]
command = "/usr/local/bin/check-tool"
matcher = { tool = "file_*" }

[[hooks.post_tool]]
command = "/usr/local/bin/record-tool"

[[hooks.speaker_selected]]
command = "/usr/local/bin/check-speaker"

[[hooks.post_turn]]
command = "/usr/local/bin/record-turn"
```

Only `pre_tool` and `post_tool` accept an optional `matcher`. Omit it for all
tools, including MCP. A `tool` pattern alone matches non-MCP names such as
`file_edit`, `remember`, `a2a_send`, or `dream_suggest`. Use
`matcher = { alias = "repo", tool = "search_*" }` for original tool names on
the exact configured MCP server `repo`. Kuru matches the whole name,
case-sensitively, using the same `*` (zero or more characters) and `?`
(one character) as MCP filters. Patterns must contain 1–256 characters
including a non-whitespace character. Controls, brackets and braces are
invalid. Unmatched entries start no process, consume no hook budget and
produce no observation. Remaining entries keep their configured ordinals.
Changing an effective repository matcher requires workspace review again.

Each event accepts at most 16 commands. A command accepts at most 64 arguments
and a stdout limit of 1–262,144 bytes (default 65,536). A request is at most
256 KiB, stderr capture is at most 64 KiB, and one annotation is at most 16 KiB.

By default a hook can run while it exchanges bounded request or response bytes.
Five seconds without progress causes a failure. Set `timeout_ms` (1–120,000)
for an elapsed-time limit on the command, even if it is producing output.
Explicitly setting 5,000 therefore has a different effect from omitting it.
This distinction participates in workspace review.

Each conversation or standalone dream operation permits 1–1,024 hook invocations
(default 256) and 1–1,048,576 aggregate annotation bytes (default 262,144).
There is no aggregate time limit unless you set `hooks.max_total_ms`
(1–600,000). This optional budget counts active hook time, including cleanup,
once across overlapping commands. Provider inference and ordinary tool time
do not consume it. Exhausted pre or speaker budgets prevent dispatch.
Exhausted post or annotation budgets record a separate failure and leave
settled work unchanged. A higher-priority configuration layer replaces an
event's complete command array in normal TOML layering order.

Commands run in declaration order. `pre_turn` may allow, deny, or rewrite the
pending input. `pre_tool` may allow, deny, or rewrite only the proposed
arguments; a rewrite that names a different tool fails that hook, and no later
hook, permission evaluation, or dispatch follows. Kuru refuses a call that the
runtime would dispatch itself unless it names a tool offered for that request and
phase, whether the model proposed it or a hook rewrote it. Deliberation offers
only its cognition tools, and a dream offers only `dream_suggest`. Other speaking
calls go through the tool host, which checks their exact final name and
arguments. Every rewrite then passes the same input, schema, budget, root,
instruction, and permission checks as an unmodified value; a hook cannot reuse an
earlier grant or widen authority. `speaker_selected` may
observe or stop the already-validated selection. It cannot name another speaker
or cause a second selection. `post_tool` and `post_turn` may observe or annotate
settled work. A post failure does not change a tool effect, result, receipt,
usage, answer, or durable conversation, and later post hooks still run.

Directed `exchange` questions and replies stay with their participants.
A `delegate` brief and its result also stay private at each handoff. Hooks
for both actions receive an empty argument object
and the post hook gets only a private result marker and error status.
A pre hook may still deny dispatch. A changed argument object fails
admission. Free-form denial reasons and post annotations stay out of
history.

A rewritten `pre_turn` input replaces the original in every provider
projection of that turn: its own requests, every later turn's
public-transcript context for every part (including parts that did not take
part in the rewritten turn), resumed sessions, forks that inherit the turn, and
context compaction. The model therefore sees only the rewritten text as the
user's request, and its view of the conversation matches what it received. If
an interrupted turn is retried and its hooks no longer rewrite it, later
projections use the original input that the retry actually sent. The
user-facing public transcript, session history, `kuru sessions export` and
terminal view keep the user's original input.

Kuru keeps two private provenance records for a rewrite, and neither is ever
sent to a provider:

- Each participating part's private history retains the rewritten input,
  preceded by a durable `kuru-hook` record (`event: pre_turn`,
  `outcome: rewritten`, with the session, operation, invocation, turn and
  rewriting hook indexes). Hook-authored text is therefore never stored as
  indistinguishable user speech. The retained rewritten text remains ordinary
  context for that part's later turns.
- Before any provider request, Kuru stores one turn-scoped record with the
  rewritten input and the same identities, but not the original. Every public
  transcript projection of that turn uses it in place of the original. A
  retried attempt that sends the original replaces it with a `cleared` record
  that carries no input.

`kuru memory export` is a full-project export, so it includes both private
records and therefore the rewritten text, but neither contains the original.

In a dream, a call must still be `dream_suggest` and pass the authored
proposal cap and dream validation. Dream annotations stay in the candidate
memory view and disappear if that candidate is abandoned.

Annotations are separate private hook records. Post-tool annotations are
eligible for the receiving actor's next request alongside the unchanged result;
post-turn annotations are eligible only for later context. Ordinary visibility
and context fitting may omit older annotations, and no annotation starts an
implicit provider turn. Completed exact retries return their stored outcome and
do not rerun hooks, providers, or tools. A refused `pre_turn` has no provider or
tool dispatch, so an explicit retry of that unfinished turn may run its pre
hooks again. Configured commands can have external effects; Kuru does not
promise exactly-once effects for a retried hook command.

Configured hook commands are reviewed process authority under [workspace
trust](#workspace-trust). Kuru retains the reviewed project directory, supplies a
finite compatibility environment without provider credentials, closes stdin
after one request, bounds and drains output, and owns the child process tree
through success, failure, timeout, cancellation, or caller loss. A turn, a dream,
and tool-host shutdown wait for owned hook trees to be reaped, including trees
whose callers were cancelled, before they return and before the project writer
lease can be released. Kuru reports a stalled launch or cleanup and retains
ownership until it can confirm settlement. After a hook exits, Kuru requires
complete output within any configured deadline. A pipe held open without
progress for five seconds fails the hook. Kuru does not sandbox hook commands.
An approved command runs with the user's filesystem, process, and network authority.
Hook protocol handling never invokes another lifecycle hook.
A Kuru run started by an owned hook command keeps ordinary trust, admission,
provider, and tool checks but suppresses lifecycle-hook dispatch for that nested
process, preventing the hook chain from starting itself again. Owned hook
launches mark their children with `KURU_INTERNAL_LIFECYCLE_HOOK_ORIGIN=1`. Any
Kuru process that inherits that value reports each matching hook as a
`suppressed` hook outcome at its lifecycle boundary and runs none of them. Do
not export the variable in an ordinary shell.

On Windows the finite hook environment keeps an inherited `PSModulePath`, so a
deliberate module setting reaches a generic hook command. The exception is a
hook that explicitly runs the system's stock Windows PowerShell
(`WindowsPowerShell\v1.0\powershell.exe`): Kuru removes the inherited value so
that edition reconstructs its standard module paths. Hooks do not receive the
built-in shell tool's `$PSHOME` module bootstrap, which is specific to that
tool. A cold stock PowerShell 5.1 start, such as the first hook after sign-in or
on a fresh profile, can exceed five seconds of silence. Set `timeout_ms`
on each Windows hook that runs stock PowerShell to allow for its cold start (up
to the 120,000-millisecond maximum). If you set `max_total_ms`, allow enough
active time for all hooks in the operation.
See [hook protocol](protocols.md#lifecycle-hook-protocol) for the exact request
and decision shapes.

## Tool permissions

Tools use `allow`, `ask` or `deny` decisions after workspace trust and the
existing file-root checks. The legacy `allow_write` and `allow_shell` booleans
are fallback rules. A true value allows the call. A false or unset value
requests approval, which [Auto](#automatic-review) can handle for eligible calls. A direct CLI command or unattended operation that needs approval
returns a permission-required refusal without executing or waiting for input.
Use an explicit `deny` rule when an operation must never be approved.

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

See [serving a pool](protocols.md#serve-a-pool-over-stdio) for an example.

Selectors use exact native names (`file_read`, `image_read`, `file_list`, `grep`, `glob`, `lsp`,
`file_write`, `file_delete`, `shell`, `shell_start`, `shell_poll`, `shell_kill`, `web_fetch`, `web_search`, `delegate`, `ask_user`), an MCP configuration alias and original server tool
name, or an outbound A2A configuration alias. To write an MCP rule, copy
`mcp.alias` and `mcp.original_name` from `kuru tools` into the selector's
`alias` and `tool` fields. File patterns are anchored to the validated
project-relative path; they cannot authorize an outside or protected target.
Shell commands and MCP arguments do not have pattern matching.
`file_edit` is an exact-context mutation and uses the same `file_write` native
permission selector for its target; no separate path grant is inferred.

The [background shell tools](protocols.md#background-commands) take no
path selectors. `shell_start` inherits the effective `shell` decision.
Its own selector can tighten that decision. `shell_poll` and `shell_kill`
allow the initiating part by default. A mode can separately set
`work.background_results` or `work.background_takeover` to `active_peers`
instead of `initiator_only` for peer reads or stops. Each operation
still observes its own rules. A `shell` denial also blocks all three
for every part, including reads of a running job. You and the runtime
can still stop the owned tree.

[Hosted search](protocols.md#hosted-web-search) and `web_fetch` each
default to ask. To disable search, set
`selector = { kind = "native", name = "web_search" }` and `action = "deny"`.
Search rules take no path. A session or always grant covers every query
within its scope, as does a matching `allow` rule.

`ask_user` lets an acting part ask one [public question](interface.md#public-questions).
It is allowed by default. Set `selector = { kind = "native", name = "ask_user" }`
and `action = "deny"` to withhold it. An `ask` rule presents just the
question. An answer grants no permissions. This selector takes no path.

`image_read` checks every matching `file_read` and `image_read` rule.
A deny wins over an ask and an ask wins over an allow. Set a path-specific
`image_read` ask for screenshots that could show secrets. An actor reaching
a new directory still needs separate trust for its project instructions.

Up to 128 rules are supported. File patterns contain at most 512 Unicode
characters: `*` and `?` match within one path segment, while a whole-segment
`**` spans zero or more segments. `.` names the project root for listing.
Absolute paths, drive prefixes, backslashes, traversal, control characters and
bracket/brace pattern syntax are rejected.

Any matching `deny` wins, followed by `ask`, then `allow`, independent of rule
order. Only when no explicit rule matches do the legacy booleans apply. Ordinary
reads/listing and configured MCP/A2A calls otherwise remain allowed after trust.
A higher-priority configuration layer replaces the entire `permissions` array.

The TUI offers once, session, always and deny. Once covers the exact invocation.
Session and always cover the displayed scope: one exact file target, or the whole
shell/MCP/A2A tool. Filename metacharacters stay literal in these grants. Session
grants end with the running session, including before resume. Always grants are
stored privately outside project memory and bind the workspace's native identity,
reviewed authority manifest and effective permission/tool routes. A changed
authority context invalidates them. `/permissions` inspects and revokes grants;
explicit deny still wins over a saved grant. Closing or cancelling an unanswered
prompt does not authorize execution.
Tool execution stops if the checked project directory is renamed or replaced;
reopen Kuru from the intended directory to establish its current workspace context.
If an exact scope cannot be displayed without shortening or redaction, only
once and deny are available; Kuru will not remember a scope the prompt did not
fully show.

### Automatic review

In an interactive session **Auto** is the default for your own text requests. For example, ask Kuru to fix a typo in `docs/setup.md`. If the proposed edit matches your request, Auto can approve that edit once. It gives the part no standing access to the file. A clear conflict can be denied. When the reviewer is uncertain, unavailable or takes over eight seconds, Kuru asks you.

Use **F5** and **Tab** to reach **Review**, or type `/permissions review`. Select a row with the arrows and press **Enter** to change it. Plain mode offers the same choices by number.

| Command | Effect |
| --- | --- |
| `/permissions explicit` | Ask me about each unresolved action. Cancel an in-progress automatic review. |
| `/permissions auto` | Review eligible actions automatically. |
| `/permissions guidance` | Edit one line of private instructions, up to 2,048 bytes. Save a blank line to clear it. |
| `/permissions reviewer provider` | Use the current provider, the default. |
| `/permissions reviewer jev` | Review the data sharing notice and confirm to use TypeSafe's Jev with `TYPESAFE_API_KEY`. |
| `/permissions reviewer local` | Use the local model, or review its download before switching. |
| `/permissions local` | Install or manage the shared model. |
| `/permissions shell review` | Review the risk and confirm automatic review of ordinary unrestricted commands until this session ends. |
| `/permissions shell ask` | Stop automatic review of unrestricted commands. |
| `/permissions history` | Inspect up to 32 recent outcomes, reasons, elapsed times and reported token counts. Delete clears this in-memory list. |

Kuru saves mode, reviewer and guidance privately on this machine for this checkout. When you change reviewers, Kuru uses the new reviewer for requests you submit afterward. If a queued request was submitted under a different reviewer, Kuru asks you about unresolved actions. Switching conversations clears the review history and resets host shell review to **Ask me**, even in the same terminal.

**Changing a request mid-turn.** Adding a message to the running turn cancels any automatic review in progress. So does answering or dismissing a part’s question. Kuru keeps the new text out of that turn’s permission review and asks you about unresolved actions for the rest of that turn, even if you withdraw the message. Use **F9** to queue a separate turn without interrupting the current review. Your next turn uses your saved settings.

Guidance such as “Ask me before editing generated files” helps the reviewer interpret the request. Use a permission rule for a requirement that must hold even if the reviewer makes a mistake.

**What the reviewer sees.** A review can send your current request, guidance, exact operation, target, arguments (including proposed file contents) and applicable shell privileges to the selected service. Keep secrets out of guidance. Kuru checks for sensitive data, rejects oversized inputs and leaves conversation history, private part memories and tool results out of the review prompt. The reviewer has no tools. Provider usage or charges may apply. The history shows review usage separately from the conversation estimate.

The official OpenAI API-key route uses Decisions. For an eligible file write, edit or foreground shell command, Kuru asks about authorization, conflicts and risk alongside the verdict in one request. An approval needs strong evidence that you authorized the target and every effect. If the answers disagree or a question goes unanswered, Kuru asks you.

ChatGPT subscription access stays on the subscription. Other completion routes use an isolated request, preferring a listed small model on supported official routes and using the configured model on compatible endpoints. Where supported, a low-effort review can get one more pass for an ambiguous result. Kuru never switches to another service to recover a failed review.

**What still needs you.** Existing rules and applicable grants take priority in both modes. A matching `deny` blocks, an `allow` permits and an explicit `ask` without a grant goes to you. Only a default request for approval can go to Auto. Workspace trust, exceptions to a restricted shell profile, protected targets and recognized high-impact commands stay human decisions. The default unrestricted shell also asks unless you separately opt in for this session. A shell command runs with the selected profile's full privileges.

For example, after you opt in to shell review, Auto can consider `kubectl rollout status`. If a command such as `kubectl rollout restart` or `Restart-Service` still needs approval, Kuru asks you directly, including for a background launch. This check recognizes literal command words. It cannot identify every operation hidden behind a script or alias.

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

### Worker handoffs

In an authored mode's `[statements]`, use one `work.handoffs` choice.
The default `"parts"` keeps handoffs between peers. Use `"none"` to disable
handoffs or `"workers"` to send tasks only to
[temporary workers](architecture.md#temporary-workers). For a mix, give
each destination a positive integer weight.

```toml
[statements]
"work.handoffs" = { value = { mixed = { parts = 1, workers = 3 } } }
"work.workers" = { value = { depth = 2, fan_out = 1 } }
```

At `max_tool_calls = 10`, that allows up to three peer tasks and eight
worker starts. Each share rounds up, and **all** tools together still get
only ten calls. With one slot, either destination can use it. These
ceilings reserve no slots and do not change workspace access.

The optional second line limits each part or worker to one direct worker
per turn. A part can ask a worker, which can ask one more. Set `depth = 1`
for direct workers only. The defaults and maximums are three levels and
four direct workers per requester. Specify both limits as positive
integers. The limits alone cannot enable delegation. Starts at any depth
use the same handoff share and turn budget.

The `delegate` tool asks before sharing a brief of up to 4,096 UTF-8 bytes.
A saved grant covers further briefs in its scope. Its selector takes no
path. To disable it, use `action = "deny"` with
`selector = { kind = "native", name = "delegate" }` in a permission rule.
Direct tool commands cannot supply the required active turn.

Worker tool calls use the initiating part's grants. For example, a
session grant to read one file still covers that file when a worker
acts for the part. A second path needs its own authorization.
Permission prompts identify the worker and initiating part.

### Shell profiles

The built-in shell is **unrestricted** by default. An approved command can
read Kuru's private state, change files outside the project and use the
network. A command still needs [tool permission](#tool-permissions) in every
profile. The profile applies to `shell`, `shell_start` and the terminal's
`!command`. Hooks, editors and configured MCP servers have separate authority.

```toml
[shell]
profile = "read-only"
network = false
writable_directories = []
```

| Requested profile | File access | Network |
| --- | --- | --- |
| `unrestricted` | Your account's permissions | Your account's permissions |
| `read-only` | No writes or access to Kuru's private state | Off unless enabled |
| `workspace-write` | Writes in the workspace, a private temporary directory and selected extra roots, subject to protected paths | Off unless enabled |

The original terminal may offer one unrestricted attempt of the exact
operation after any hook rewrite. A setup refusal means the command
never started. If a foreground command instead exits unsuccessfully
with a permission diagnostic, **retrying can repeat earlier effects**.
The diagnostic can come from the command itself. Check the full preview
before pressing **1**. Press **4** to decline. Ctrl+C during retry
review cancels the operation and keeps the first command's filtered
result. A deny rule, managed profile lock, headless call or
incomplete preview precludes the
exception. Kuru never retries automatically. A background job that has
started cannot ask for a retry later.

Choose `--shell-profile read-only` at launch or use `/shell-profile` to
inspect and `/shell-profile workspace-write` to change an idle session.
New and resumed sessions return to the launch settings. Existing jobs
keep their original authority. Managed configuration can set the same
`profile` under `[defaults.shell]` and `[constraints.shell]` to lock it.
Changes from repository configuration require workspace review. A profile
different from the launch profile cannot reuse or save shell grants.

Workspace review and `/shell-profile` list the network setting and the
extra write paths, including settings that would apply after a profile
change. The model’s shell description omits those paths.

`network` only affects restrictive profiles. `writable_directories` only
affects `workspace-write`. Choose up to 16 distinct absolute local directories,
each up to 4096 bytes, without parent traversal. Avoid filesystem roots.
These settings persist across profile switches in the same invocation.

#### Restrictive profiles on macOS

On macOS, Kuru uses the system launcher `/usr/bin/sandbox-exec` for
each restricted command and its descendants. The
[macOS manual](https://man.freebsd.org/cgi/man.cgi?manpath=macOS+27.0&query=sandbox-exec&sektion=1)
marks the launcher deprecated. If setup fails, Kuru refuses the call.

**Read access** is limited to the workspace, any granted write directories
and selected system programs, libraries and runtime files. Directory
listings can show protected names. The exclusions below apply inside every
root, including extra directories. Name matching ignores ASCII case.

| Protected class | May read contents | May write |
| --- | --- | --- |
| The whole Kuru data directory, including sign-in, memory service records and other local users | No | No |
| The local service directories `kuru-service-*` and other commands' temporary directories `kuru-shell-*` | No | No |
| `.git`, `.kuru`, `.codex`, `.agents`, `.claude`, `.ssh`, `.aws`, `.azure`, `.gnupg`, `Keychains` | No | No |
| `.mcp.json`, `auth.json`, `credentials.json`, `memory.sqlite`, `memory.db`, `.env`, `.env.*`, `.kuru-edit-*` | No | No |
| `AGENTS.md`, `CLAUDE.md`, `mise.toml`, `hk.pkl`, Kuru's user configuration | Within an allowed tree | No |

The restrictions follow symbolic links and prevent new hard links.
**A public hard link that already exists can expose the same contents
under a permitted name**, including for writes. Kuru refuses multiply
linked private records on checked opens. Avoid sharing sensitive files
by hard link. The profiles do not protect against another process running
as you that replaces paths during launch.

**Network access** is off by default, including loopback and local
sockets. Enabling it permits outbound IP traffic and system name
resolution. Local services, including Kuru's endpoints, remain off limits.
There is no per-host filtering.

Restricted commands start with `PATH=/usr/bin:/bin` and `LC_ALL=C`.
Workspace-write also sets `HOME`, `TMPDIR`, `TMP` and `TEMP` to a fresh
private directory for the command. Keep durable outputs in the workspace.
Choose existing extra directories without symbolic links. A workspace or
extra directory under a protected name, such as `.git`, `.claude` or
`Keychains`, can be refused before launch. The shell may list the name
and metadata of a protected entry. Recursive searches still cannot open it.

The system developer launchers for `git`, `make` and `python3` need access
to developer tools outside this profile. Programs that rely on
`posix_spawn`, including `xargs`, may also fail. Kuru blocks that operation
because it can move descendants out of the process group Kuru stops on
cancellation. A restricted shell can signal children in its own sandbox.

#### Restrictive profiles on Linux

Kuru checks the current host on each restricted launch. It uses Landlock
and seccomp notifications on Linux x86-64 and Arm64. It requires an
unprivileged account, a single-threaded launcher, procfs and working
descriptor transfer. Outbound network also needs permission to duplicate
a child socket. Containers, security policies and older kernels can deny
these facilities. Kuru then refuses the operation before starting your
command. The [Rust host example](../apps/kuru-tui/samples/host.rs) shows
how to opt into early child dispatch.

The [protected names](#restrictive-profiles-on-macos) and user
configuration rules above also apply on Linux, with `keyrings` in place
of the macOS credential directory. Selecting a named local user keeps
the entire Kuru data directory private. If the directory or selected
user's path changes during launch, Kuru can refuse the command. Directory
listings and metadata can still reveal names, sizes or existence. Kuru
refuses link traversal, nested mounts and multiply linked regular files
in the workspace and extra roots. Keep private data and workspace roots
out of system program and library paths. Do not use a root that another
process can move or replace during the command.

Kuru checks the contents of a directory before moving it. The move fails
if it would carry a protected name, if Kuru cannot verify the contents,
or if the tree exceeds 4,096 entries or 32 directory levels. Keep other
processes from changing that tree during the move. File and directory
creation honors the calling process's `umask` and the parent directory's
default access control list.

Expect ordinary shell builtins and simple system tools. The environment
uses the same fixed search path, locale and private workspace-write
temporary directory described above. Only system images may execute.
The launcher allows fork and blocking vfork but denies thread creation,
so threaded search tools, builds and language runtimes may fail.
It permits a narrow query for a system utility's own executable path.
Network off denies all connections. Enabling network permits connected
TCP and UDP to non-local IP destinations. Other commands can still run
while a connection is pending. Each restricted shell can have up to 32
blocking connection requests pending at once. DNS lookup, inbound sockets,
loopback and local service access remain unavailable.

#### Restrictive profiles on Windows

On Windows x64 and Arm64, a restricted command starts in stock Windows
PowerShell with a fresh [less privileged AppContainer](https://learn.microsoft.com/windows/win32/secauthz/implementing-an-appcontainer).
Windows applies the restrictions to the shell and its descendants. Kuru
checks the process token and Job, loads the standard Management and Utility
modules and checks the file channel before sending your command. If setup
fails, Kuru refuses the command. This also applies to background jobs.

**Working with files.** Use literal paths in the initial PowerShell session.
For example, `Get-Content -LiteralPath 'notes [draft].txt' -Raw` reads a
UTF-8 file in the workspace. With `workspace-write`, you can also run
`'done' | Set-Content -LiteralPath 'result.txt'`. Kuru checks each operation
against the live directories. It never grants a program direct access to
the project. Native programs, .NET file methods, module-qualified commands
and child shells do not get these file commands. Windows may start child
PowerShell sessions in `ConstrainedLanguage` mode because they have no
directly writable temporary directory. Some .NET methods and types are
unavailable there.

| Operation | Supported commands |
| --- | --- |
| Inspect a directory or file | `Get-Location`, `Set-Location`, `Get-ChildItem`, `Get-Item`, `Test-Path` |
| Read text | `Get-Content` with optional `-Raw` |
| Write UTF-8 text | `Set-Content`, `Add-Content`, `Out-File` with optional `-Append` |
| Create a file or directory, remove a file | `New-Item`, `Remove-Item` |

These commands use a logical working directory (`$PWD`). Use one path at a
time. Wildcard expansion and recursive operations are unavailable. Each
request handles up to 1 MiB of data, 32 path components below a root and
4,096 entries in a listing. Larger requests fail. `Out-File` and redirection
(`>` and `>>`) open the file first, then write each record as it arrives.
Use `Set-Content` to collect text into one checked write. Writes change live
files and can survive a later failure or cancellation.

**File boundaries.** Use existing directories on fixed local drives.
`read-only` allows workspace reads and no writes. `workspace-write` adds
writes in the workspace, access to the configured extra directories and
a private `$env:TEMP` that Kuru removes after the Job exits. The
[protected names](#restrictive-profiles-on-macos) apply across these roots,
apart from the macOS-specific `Keychains` directory. Kuru withholds its
whole data tree, checks expanded short names and refuses reparse points
and multiply linked files. Keep private files out of locations explicitly
shared with Windows apps. Windows can still expose system programs,
libraries and resources made available to restricted apps.

**Network.** Neither profile grants network access by default. Enabling
`network` adds Windows' outbound internet capability. It does not grant
loopback, access to private local services or a per-host exception.

The default `unrestricted` shell and any approved unrestricted attempt run
with your account's file and network access. A Windows Job manages process
lifetime only. If isolation is required, decline the unrestricted attempt.

## Workspace trust

Automatic `[packages]` declarations name up to 32 expected packages, each
pinned by a lowercase SHA-256 digest. `kuru trust status` identifies missing
content. A change to an expected digest requires new review. The declaration
has no installation or activation effect. See the [package guide](../apps/kuru-docs/reference/packages.md)
for the separate personal review, program authority and override rules.

Kuru reviews effective process, mutation, endpoint and prompt authority supplied
by automatically discovered ancestor `.kuru/config.toml`, `AGENTS.md`,
`CLAUDE.md` and their checked imports
before activating it. This includes an `AGENTS.md` at the project root and any
automatic source under your home directory; location alone does not make a file
an explicit caller input. The [standing instructions](#standing-instructions)
you place in Kuru’s own user configuration directory have separate authority.
The trust subject is the exact canonical `-C` directory and its current native
directory identity. Approval does not inherit to parent or child directories.

On macOS, Kuru uses the volume UUID and file number when the filesystem
provides both. A new mount number after a restart then preserves the same
workspace and instruction identities. Other filesystems keep mount-specific
identities. When upgrading from mount-specific records, review the workspace
and permission grants again. Kuru cannot verify an older record by file
number alone. For MCP sign-in, see [account recovery](protocols.md#mcp-account-recovery).

User defaults, managed policy, the untracked project-local file, an explicit
`--config` file and CLI flags are deliberate caller inputs. Their effective
values normally carry their own authority. A configured [language server](#language-servers)
also needs review for the exact checkout because it can execute project code. A later
explicit value can disable repository authority that is no longer effective;
it cannot reclassify a remaining repository-origin claim.

```sh
kuru -C /path/to/project trust status
kuru -C /path/to/project trust approve
kuru -C /path/to/project trust approve --yes
kuru -C /path/to/project trust revoke
kuru -C /path/to/project --trust-workspace-once tools
```

`trust status` displays the normalized root, automatic project sources, safe
claim descriptions and whether the complete current manifest matches its stored
approval. The project-instructions claim lists its bounded source labels in
outermost-to-most-local order and never prints instruction contents. `trust
approve` reviews and stores that complete manifest; `--yes` is the explicit
noninteractive form. Any effective ancestor authority addition, removal or
value change, or any changed ancestor/root instruction source, invalidates the
stored base approval. Changed nested sources invalidate their exact nested
grant and require review when reached; they do not silently widen the base.
Changes to a literal top-level mode, model or effort, budgets, dreaming,
memory offline state or timeouts leave it valid. Changes to project-supplied
provider assignments require review. Introducing or changing a repository
[environment reference](#environment-references) requires review.
`trust revoke` removes the exact root's record without confirmation. Status and
an absent revoke create no trust directory, lock or record.

`--trust-workspace-once` authorizes only the current command's applicable claims
and writes no approval. A matching complete stored approval may satisfy a command
that uses only part of the manifest; individual stored claim digests are audit
data and never act as partial grants. Without an approval or the one-time flag,
noninteractive commands fail with a bounded review and the remedy. Interactive
TUI startup asks before entering the alternate screen and offers continue once,
approve the complete configuration, or cancel.

When an actor first reaches nested `AGENTS.md`, `CLAUDE.md`, or their bounded
imports through an authorized file path, the terminal shows the new complete
manifest and offers **once**, **persist**, or **deny**. Nested persistent grants
are bound to the exact active path-source set and complete manifest in the same
root approval record; they do not widen the root-only startup grant. `trust
revoke` removes both base and nested grants. A changed or newly reachable
source needs fresh review. A headless `run` without a matching stored approval
or `--trust-workspace-once` returns a trust-required tool result with a review
remedy. A newly instructed write or delete has no effect on its first call:
Kuru settles that call and asks the actor to replan with the updated prompt.
Other tool calls from the same pre-discovery provider response also settle
without effects. An approved read or search can return its reviewed result.
An unsafe approval record still permits an explicit once choice, while
persistent approval requires revoking or repairing that record first.
When the operating system refuses or fails to read the record or its data
directory, for example after a permission change, status names that error
instead of reporting invalid state. Approving again would repeat the same
read, so restore the owner's access to the record or data directory and retry.
A record that becomes unreadable while a nested review is pending fails that
publication with the read error.

The activation sets are command-specific:

| Commands | Automatic ancestor authority checked before activation |
| --- | --- |
| `login`, `logout`, `config`, `trust ...`, `update` | None; login/logout use the fixed ChatGPT route, config omits saved preferences, and revoke does not parse current workspace configuration |
| `auth` | Selected API connection and its own key setting. Other providers remain unchecked. |
| `sessions`, `memory ...`, `undo-dream` | Configured memory executable and cache paths |
| `models` | The selected API connection. Configured memory paths are also checked when loading saved selections without both `--provider` and `--model` |
| `tool` | Configured memory paths used while loading saved selections, built-in write/shell defaults, permission rules, and stdio/HTTP MCP configuration |
| `tools` | Built-in write/shell defaults, permission rules, and stdio/HTTP MCP configuration; catalog inspection does not activate memory paths |
| `run`, `dream`, `serve`, interactive TUI | All applicable project-instruction, memory, provider, lifecycle-hook, write, shell, permission-rule, MCP and external-agent claims |

The other rows do not construct peer prompts, so they do not consume the
project-instructions claim. Reading a snapshot for `config` or trust inspection
does not inject its instruction bytes or activate a provider.

`kuru --provider codex --model MODEL models` and the equivalent explicit
Responses invocation inspect the selected provider's catalog without loading
saved project preferences, opening memory or migrating legacy data. Other
`models` invocations retain their saved model and effort selection behavior.

Review output and configuration errors escape and bound source labels and hide
MCP arguments and environment values, URL queries and credential values. Approval
records live in checked private files under `<data-dir>/trust/workspaces`, outside
Dolt and the tool root, and contain digests rather than configuration values.

Workspace trust authorizes configuration; it does not restrict an approved
process or approve a tool's pending ask. Automatically discovered permission
rules are part of the reviewed manifest. Unrestricted shell and stdio MCP
processes retain your account's process authority.
Kuru retains the reviewed workspace directory and detects an observed pathname
replacement before configured cwd-based launches. On Unix, a replacement can
still race between that check and child startup; this is not an atomic cwd binding
or an OS sandbox.

The public Responses `/models` catalog does not advertise a default chat model
or supported reasoning efforts. With `provider = "responses"`, set an explicit
`model` (or `--model`) and, when needed, `effort`. Kuru passes these through and
surfaces provider validation errors; it does not select an arbitrary audio or
embedding model from that catalog.

`max_rounds` is 1–64, `max_tool_calls` 1–1024 and `max_parallel` 1–64.
`max_parallel` applies separately in each session. It bounds both peer work and
concurrently running independent native reads. Permission or instruction
decisions can still force a call onto the serial foreground path. Waiting for
a permit or a permission answer does not consume the
[worker replacement allowance](architecture.md#peer-and-relationship-state).
`max_parts` must fit the built-in topology and cannot exceed 128.
`dream_every = 0` disables periodic dreaming; explicit and session-end dreaming
remain separate. Set `dream_on_exit = false` to disable exit dreaming.

## Authentication

The default `codex` provider uses ChatGPT subscription authentication and direct
HTTP requests. Run `kuru login` for browser sign-in, `kuru login --no-browser`
to open the printed URL yourself, or `kuru login --device` for device
authorization. No Codex executable or app-server is required.

Kuru keeps ChatGPT tokens in macOS Keychain, Windows Credential Manager or
Linux Secret Service. The private `auth/openai` folder in the
[data directory](#storage-and-authority) holds the binding, or the tokens
themselves when the host lacks a credential facility. On Linux, a missing
default session bus socket indicates absence. A broken or unreachable
`DBUS_SESSION_BUS_ADDRESS` stops sign-in. Use the same `--data-dir` or
`KURU_DATA_DIR` for login and subsequent commands. Workspace
file tools exclude this directory. An approved shell command or another
process running as you may still request credentials from the operating
system. Kuru never imports another application's credentials.

An ordinary subscription command such as `kuru --provider codex models`
moves an old file sign-in to the native store after a checked readback.
[Status and recovery](../apps/kuru-docs/guide/authentication.md#where-your-sign-in-is-kept)
explain how to resume after interruption. Unlock the desktop service or
restore access for the current executable after a refusal. Once native,
a sign-in stays bound even when the service is unavailable.

`kuru auth` prints redacted local status without creating credentials or opening
project memory. It does not prove that a live model request will succeed.
`kuru logout` requests [revocation](protocols.md#openai-authentication-and-models)
and signs out locally. Environment API keys stay unchanged.
The [terminal account controls](usage.md#authentication-and-service-commands)
use the same operations. A private `destinations` directory stores opaque
approvals bound to the canonical project, its physical memory store and
either the ChatGPT account or the exact API endpoint and protocol. A new
alias, model or credential at that endpoint reuses the decision. A new path,
protocol or host requires [review](usage.md#authentication-and-service-commands)
before it can receive existing project context. The decision is separate
from workspace trust and stays outside transcripts and memory backups.
Signing out leaves these approvals intact. Restoring a store requires fresh
review.
Kuru refreshes its own session when needed;
if refresh fails or its outcome is uncertain, follow the error's sign-in guidance.

The `responses` provider uses the API key from `api_key_env`, which defaults to
`OPENAI_API_KEY`, and sends requests to `api_base`. These settings apply only
to API-key requests. ChatGPT credentials use the fixed subscription service
and are never sent to `api_base`. Provider selection is explicit: a failed
ChatGPT login or request does not switch to API-key access.

The former `codex_command` option has been removed. Delete it from existing
configuration and run `kuru login` to establish Kuru's own session. Existing
`provider = "codex"` selections remain valid.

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
the conversation and authorized tool results. See [Chat Completions](protocols.md#chat-completions)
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

## Language servers

Code intelligence starts off. To enable it for Rust, name an installed
stdio server and the extensions it owns, then review `kuru trust status` and
approve this checkout. Every configuration source requires this review.

```toml
[lsp.rust]
command = "rust-analyzer"
extensions = ["rs"]

[lsp.typescript]
command = "typescript-language-server"
args = ["--stdio"]
extensions = ["ts", "tsx"]
```

Configure up to 64 servers. Each key supplies the language ID. Give a
command name on PATH or a path to the executable, up to 256 arguments
and 1–64 extensions without dots. Language IDs and extensions use 1–64
ASCII letters, digits, underscores or hyphens. Extensions must be unique
across servers, ignoring case. Remove an entry to stop using that server.
Kuru never installs or updates these programs. Comparing diagnostics after an
edit needs a server that answers diagnostic requests or publishes a document
version. `rust-analyzer` does. `typescript-language-server` does neither, so it
serves direct queries and navigation only. A trusted server runs with
your process authority and may open other files or run project commands.

`kuru tools` checks command availability without launching language servers.
See [language queries](protocols.md#language-queries) for file permissions,
diagnostics and failure handling.

## MCP servers

A server has exactly one transport: `command` for stdio or `url` for HTTP.
Aliases namespace the tools exposed to parts. At most 64 servers are accepted.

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
```

Stdio servers may have an `env` table; avoid storing credentials in shared
configuration. HTTP entries cannot contain process arguments or an `env` table.
Their optional `header_env` table maps bounded HTTP header names to environment
variable names; literal header values and protocol-owned headers are rejected.
Resolved values are limited to 16 KiB each and 64 KiB across one server.
Resolved values stay out of configuration, status, diagnostics, and discovery
cache records.

Kuru detects the revision automatically. It uses per-request metadata on
`2026-07-28` and a handshake on `2025-11-25`, `2025-06-18`, `2025-03-26`
and `2024-11-05`. Leave `Mcp-Method`, `Mcp-Name`, `Mcp-Param-*`,
`MCP-Protocol-Version`, `Mcp-Session-Id` and `Last-Event-ID` out of
`header_env`. The per-request revision never resumes an interrupted tool
response. Its effect may be unknown.

On handshake revisions Kuru sets `Last-Event-ID` when resuming an
interrupted Streamable HTTP response by GET, using the same endpoint and
headers. A session-bound HTTP 404 triggers one new session and a fresh tool
listing. An expired tool call still fails and is never replayed. See the
[MCP protocol](protocols.md#mcp) for limits and cancellation.

Tool progress needs no extra configuration. The terminal shows increasing
numeric reports on the pending call. Kuru refuses requests for model sampling.
An allowed server can [ask for human input](protocols.md#mcp-questions)
during its tool call. On `2026-07-28` this also applies to resource reads
and prompt fetches. Permission rules never supply a response or consent
to open a link.

On handshake revisions a trusted MCP server can request the reviewed
workspace's file URI during an operation. Kuru returns no root inside its own private data
directory. The root identifies a workspace and does not confine a server.

Enabled OAuth aliases require HTTPS and one configured `client_id`, one
`client_metadata_url`, or advertised dynamic registration. Configured scopes are
a ceiling over challenge/metadata authority. OAuth rejects static
`Authorization` and `Proxy-Authorization` references; validated nonauthorization
headers are sent only to the protected resource. Alias credentials are
generation-bound native secret-store records with no plaintext fallback. Browser
and advertised device login, redacted status, and local deletion are exposed by
the `mcp` command family; remote revocation is a separate reported outcome.

To use a public metadata client, replace `client_id` in the example with
`client_metadata_url = "https://client.example.com/kuru.json"` and omit
`client_secret_env`. Supply a non-root HTTPS document path with a URL of at
most 2048 bytes. Host a JSON document listing `client_name`, `client_id` equal
to that exact URL and `redirect_uris` including
`http://127.0.0.1/oauth/callback`. Kuru chooses a loopback port for each
browser login. The issuer must allow this port to vary and advertise
`client_id_metadata_document_supported`. Without that advertisement, Kuru
refuses login before authorization, even if dynamic registration is available.

Servers default to `enabled = true`. A disabled server is reported without
resolving its headers, starting its process, connecting, or loading cached tools.
`allow_tools` and `deny_tools` match original server tool names with `*` and `?`;
deny wins, and a nonempty allow list omits unmatched names. Filtering happens
before routes and provider-facing names are built. Enabling a server gives the
harness access to its filtered tools after trust;
permission rules can then ask or deny individual calls. Kuru's built-in
`allow_write` and `allow_shell` fallbacks govern only its own tools. Call approval
does not replace the separate trust check before MCP startup.

Tool, resource and prompt list notices refresh that alias before the next model
request. Existing allow and deny filters still apply. On 2026-07-28 Kuru
subscribes to advertised list changes on stdio or a separate HTTP POST.
A list's explicit `ttlMs` expiry also triggers a refresh at the next offer.
The 2025 Streamable HTTP revisions use a separate listening GET instead.
No new configuration is required.

After a rejected catalog refresh, `/tools` can show a live alias with a
warning. Its last complete tool listing remains callable on the same session
under the same authority and permission checks. A lost session or a change
in credentials prevents this reuse. Resources and prompts require fresh
discovery after a failed refresh.

Successful discovery writes bounded, versioned metadata to Kuru's owner-private
data directory. When a later live discovery fails, a valid
entry may appear as **stale** for inspection, but it never creates a route,
establishes availability, or grants a call. Cache state is bound to the exact
workspace authority, alias, endpoint, filters, header references, and resolved
header context. Invalid cache bytes are ignored when a healthy live discovery can
replace them.

## External agents

```toml
[external_agents]
research_peer = "https://example.com/a2a"

[external_agent_headers.research_peer]
Authorization = "KURU_RESEARCH_HEADER"
```

Use up to 64 trusted endpoints. URLs reject embedded credentials and fragments.
The optional header table names environment variables for one configured alias.
For a bearer peer, set `KURU_RESEARCH_HEADER` to the complete `Bearer <token>`
value via a secret manager. Keep secrets out of URLs and configuration.
Use HTTPS or a literal loopback IP for credentialed endpoints.

Each alias accepts up to 32 header references. Header names are unique ignoring
case. Transport and protocol headers are reserved. Environment variable names
use ASCII letters, digits and underscores and cannot start with a digit.
Resolved values are plain ASCII, up to 16 KiB each and 64 KiB total including
header names. Runtime checks include case, alias and endpoint relationships
that the schema cannot express. Changing a reference affects workspace trust
and saved permissions. The reviewed card selects streaming automatically.
Recovery and cancellation stay on this exact URL and header set. See
[outbound recovery](protocols.md#outbound-streams-and-recovery) and
[listener shutdown](protocols.md#stopping-a-listener).

## Storage and authority

Session and part histories are local durable data. The default data directory is
`$XDG_DATA_HOME/kuru` when set, otherwise `~/.local/share/kuru` on macOS/Linux or
`$env:LOCALAPPDATA\kuru` on Windows. If `LOCALAPPDATA` is unset, Windows falls
back to `$env:USERPROFILE\AppData\Local\kuru`. Each canonical project has a Dolt
database under `memory/<project-hash>/`.
`--data-dir` or `KURU_DATA_DIR` chooses a separate storage directory. Either may
be relative; Kuru resolves relative values from the invocation directory. On
Windows, memory and engine caches require local volumes with persistent ACLs;
UNC shares and device paths are not supported state locations. An OS writer lock
prevents competing Kuru processes from overwriting the same project topology;
session listing remains available without a writer lock. Restrict access to the
user data directory as you would a chat transcript. Keep it out of source control.

Kuru uses the current directory, or the directory selected with `-C`, as the
workspace. Built-in file tools and automatic configuration and prompt discovery
exclude the private data directory wherever it is located. If you open Kuru
from within that directory, conversations and memory still work and the native
file tools are unavailable. The default [shell profile](#shell-profiles)
uses your normal operating-system permissions.

Kuru includes its pinned full-Dolt engine and licenses in the executable. First
memory use verifies and extracts them locally; later runs reuse the verified
cache. These optional settings control the extracted runtime:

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
See [sealing and recovery](memory.md#project-protection).

The default engine cache is `tools/dolt` inside the data directory. A fresh cache
works offline without a separate engine installation. `offline` remains accepted
for compatibility; bundled engine provisioning never uses HTTP, and this setting
does not disable provider network calls. `cache_dir` and `dolt_binary` must be
absolute native paths; Kuru does not resolve either relative to a configuration
file. `dolt_binary` is an optional development override that must report the
supported exact version. The engine cache also holds the store template new
projects are created from (see
[memory storage](memory.md#new-projects-and-the-store-template)); data
directories that share a `cache_dir` share it. With `dolt_binary` set, new
projects are built without the template. Corrupt existing caches fail without
automatic repair. If activating a verified engine fails, the error reports the retained private
staging directory for inspection; Kuru does not automatically retry that move.

The project memory service and Dolt shut down as soon as the last client
detaches and all accepted work finishes. Overlapping commands share the
checked service. A later standalone command starts a fresh one and uses the
same stored history. Existing files may keep `memory.service_idle_timeout_secs`
(integer 0–300, default 30). Kuru still validates the key for compatibility.
Its value has no effect on shutdown.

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

- `memory service readiness deadline exceeded` after the timeout passed with no
  progress; it also reports how the wait was split: election, owner probe, spawn
  and readiness polling in milliseconds, the number of readiness polls, and what
  the last poll found.
- `memory service exited before readiness` at once when the service exited,
  with its exit status.
- `memory service ended its open before readiness` at once when the service
  ended its open without serving the command and without recording why.
- `memory service open failed before readiness` at once when the service
  reported that its open, or its startup after opening the database, failed,
  followed by the reason it recorded.

A command gets one startup interval to become the project's starter. Once
it wins election it gets a fresh interval to wait for a previous service
to release ownership. Inspection also gets one fresh interval when it
first checks the owner lock. Repeated checks never extend the wait. If two
commands start a cold project together, only the starter can rely on the
new service's progress. The second command can still fail with
`memory service election deadline exceeded`.

If the starting command leaves before attaching, its private pipe closes.
The service retires after the last client leaves and accepted work finishes.
If the starter stalls or predates the pipe, the service detects silence
from endpoint publication. See [memory storage](memory.md) for migration,
revision inspection and backups, or
[development](development.md#bundled-engine-build-inputs) for build-input settings.

Writes and shell execution require an effective allow rule, the corresponding
legacy opt-in flag, or a valid approval. Explicit deny overrides these grants.
Approving shell permits subprocess activity with your account's
permissions, including network access; the working directory does not constrain
what a subprocess can access. Built-in file tools separately enforce canonical
root containment, including symlinks, and protect instructions, configuration
and state paths.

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

Use `kuru --plain` to read [interactive chat in scrollback](interface.md#accessibility).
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

| Value | What the terminal receives |
| --- | --- |
| `desktop` (default) | A bell and, on recognized terminals, a desktop notification request reading “Kuru is ready” |
| `bell` | Only the terminal bell |
| `off` | Neither signal |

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

[Labelled code fences](interface.md#reading-fenced-code) also accept the
following optional token overrides. Each inherits the resolved role shown
here, including any override of that role.

| Token role | Inherits from |
| --- | --- |
| `comment`, `punctuation` | `muted` |
| `keyword` | `secondary` |
| `string` | `accent` |
| `number` | `warning` |
| `type`, `function` | `info` |
| `variable` | `text` |
| `operator` | `error` |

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
