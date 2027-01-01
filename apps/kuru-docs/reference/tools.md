# Tools & permissions

Kuru's runtime executes tool proposals after applying permissions and bounds. A provider supplies inference; it does not take over the tool host.

## Discover and invoke

```sh
kuru -C /path/to/project tools
kuru -C /path/to/project tool file_read --args '{"path":"README.md"}'
```

`tools` and the terminal UI's `/tools` command return one shared catalog with
built-ins, filtered MCP metadata, and a `disabled`, `live`, `stale`, or
`degraded` state for every configured alias. Use the returned identifier for a
tool on a live MCP alias; names are generated to stay distinct across servers.
Stale cached metadata is inspectable but cannot be routed or treated as a grant.

For a server with readable resources, use [`resource_list` and
`resource_read`](./mcp#read-a-resource). These take the server alias and,
for a read, the exact listed URI. Select reads with an `mcp_resource`
permission rule.

## Function arguments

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

## Tools during a turn

Any participating part with workspace tool access can propose native tools,
MCP calls and requests to [configured A2A agents](./a2a). This includes
parts still deliberating and parts doing work for a peer. A deny rule applies
to every caller. In a headless run, a call that needs your approval returns
a permission-required result to that part. The turn can continue.

`peer_send` and `peer_work` are internal actions available to parts during
a turn. The first sends a message or asks for advice. The second requests
work from another active part, which can pass the task on. The built-in
frameworks send the result back to the requester. Every transfer and call
counts against the same `max_tool_calls` limit. No handoff grants permission.

Some modes also offer `exchange` during deliberation. One part can
direct a question to a peer with a particular role. Only that recipient
can answer on the matching receipt. A permitted clarification takes an
ordinary tool call. The question and answer remain private to their
intended recipients.

## Temporary workers

Where [the mode permits it](./configuration#worker-handoffs), `delegate`
starts a worker for a specific brief. Review the whole brief before
approving. It can contain up to 4,096 UTF-8 bytes. An approval saved for
the session can also cover later briefs. The worker receives the brief,
applicable user and project instructions, and its own tool results.
Only the brief and returned result enter its requester's history.

A worker can use permitted file, search, language server, shell and web
fetch tools under the initiating part's grants. Prompts such as **worker 1
for workshop.reader** identify both. Shell authority still applies.
A worker cannot ask you questions. Its background commands stop when
it finishes, and cancelling the turn also cancels its workers.

Each worker gets up to eight model requests including retries. Every
start and tool call spends the same turn allowance as the parts' calls.
The requester receives up to 8 KiB of the result. Use `/cost` for usage
and [`/workers`](../concepts/sessions#inspect-private-worker-transcripts)
for private exchanges. A turn can answer with `"limited": true` in
`run --json`. Check `limit_reasons` for `worker-requests`,
`worker-transcript`, `worker-depth` or `worker-fan-out`. A turn can also
run out of a handoff share (`handoff-share`) or tool calls (`tool-calls`).

## Tool cards

Use <kbd>F6</kbd> to bring the next call into view or
<kbd>Shift</kbd>+<kbd>F6</kbd> for the previous one.
Click a card header or press <kbd>F7</kbd> on a selected card to expand or
collapse it. Scroll inside a long
result with <kbd>Page Up</kbd> and <kbd>Page Down</kbd>. These keys leave the
draft intact. Permission prompts, pickers and prompt search keep their own
key handling. See [Select and copy](./commands#select-and-copy) to release
the mouse for native terminal selection.

To stop one running parallel read, select its card and press <kbd>F8</kbd>.
Its siblings and the turn continue. If the read already finished, it keeps
its result. A stale selection or a serial call cannot stop another call.

Calls keep their admitted order even when parallel results arrive out of order.
Each header names the acting part and tool, the public target when available,
the outcome and retained result size in bytes. A partial preview cannot
establish whether an effect occurred.

| Outcome          | What survives                                                                                                        |
| ---------------- | -------------------------------------------------------------------------------------------------------------------- |
| Complete         | The calling part keeps its result, including any file checkpoint ID.                                                 |
| Failed or denied | The part keeps an error or refusal. Other eligible calls can continue.                                               |
| Cancelled        | The call stopped. A continuing turn receives a cancellation result in the call's original position.                  |
| Not started      | The turn ended before this proposal ran.                                                                             |
| Outcome unknown  | Dispatch may have caused an effect. Check the file, process or remote service before requesting the operation again. |

Stopping the whole turn with <kbd>Escape</kbd> leaves these receipts in the
calling part's private history for that session. Its later requests can use
them within normal context limits. The public conversation records the turn
interruption without tool results. Kuru never automatically resends uncertain
work. A pending card with no final evidence becomes **Interrupted** and
reports that its exact outcome is unavailable.

Expanded cards show matches with paths and line numbers, directory listings,
file pages, web response bodies, structured MCP data or plain text. Shell exit
status, stdout and stderr appear separately. A partial preview marks missing
updates and the settled result remains authoritative. If the card marks hidden
lines or bytes, press <kbd>Shift</kbd>+<kbd>F7</kbd> to show the full retained
result. A second press restores the preview. This cannot recover bytes omitted
before the card was created.

File writes, edits and deletes can be inspected as soon as they settle, even
while other work continues. A diff compares only the recorded checkpoint
snapshots. Each `@@` heading shows the affected line ranges. Context surrounds
each change, `-` and `+` mark removals and additions, and underlines emphasize
changed words in paired lines. Known file types use code colors. Signs,
underlines and indentation remain visible with color disabled. Tabs advance to
four-column stops. A missing final newline is marked explicitly.

For a large change, the overview samples both sides and counts hidden hunks,
hidden lines and clipped lines. Press <kbd>Shift</kbd>+<kbd>F7</kbd> to read
successive checked pages, then again to return to the overview. Each page
rechecks the same receipt. Missing, pruned, uncertain, binary, corrupt or
over-limit snapshots show an unavailable label. Pruning a checkpoint can
remove its diff without changing the conversation or current file.

Kuru projects recognized credentials out of external arguments and results.
Cognitive calls, peer messages and `a2a_send` keep arguments and results
private. Card controls never invoke or retry a tool.

Detailed cards are temporary in the current harness and session, bounded to
64 calls and a 1 MiB presentation window. Older evicted detail is marked
unavailable. Resume, historical replay and completed-turn retries cannot
recreate missing tool bodies or admission order; they do not rerun tools to
populate cards. The saved public conversation and private actor memories are
unchanged by these display limits.

## What a part receives

Each result or error gets **up to 8,192 bytes** after credential redaction.
This counts UTF-8 bytes in the JSON-escaped result string, excluding its outer
quotes. File, search, shell, web, MCP, skill, cognitive and peer tools share
the rule. Direct `kuru tool` output stops after producer capture and redaction.

| Producer             | Limit before the part's allowance                                                                               |
| -------------------- | --------------------------------------------------------------------------------------------------------------- |
| Plain `file_read`    | 2 MiB excerpt, with the beginning and end                                                                       |
| Paged `file_read`    | Files up to 2 MiB and 100,000 lines, at most 10,000 lines per page                                              |
| `file_list`          | 10,000 entries                                                                                                  |
| `grep` and `glob`    | 10,000 candidates, 2 MiB per file, 8 KiB per matched line, 2,000 matches                                        |
| `shell`              | 2 MiB each for stdout and stderr, independently. Operational failures include at most 4 KiB of completed stderr |
| `web_fetch`          | 2 MiB response, 64 KiB of redacted content from both ends                                                       |
| `web_search`         | Up to eight sources and 8 KiB total, including at most 2 KiB of cited text                                      |
| MCP and external A2A | 2 MiB per protocol record or response. Oversize records fail                                                    |
| Local peers          | 32 KiB per sent message. The mode can hide a reply or its author before the reply shares the tool's limit       |

When a part proposes several calls together, Kuru first reserves space for
required input, call IDs and the model's output. If that part can compact
its history, Kuru also leaves room for its updated summary. It allows one byte per
remaining token with a tokenizer estimate, or two with the byte estimator.
All calls divide that space equally, including calls that run in parallel.
A 256-byte minimum leaves room for status and cursors. The provider request
still has to fit its context window.

Text cuts retain both ends and report the omitted byte count. JSON stays
readable and reports `omitted_bytes`. Shell results keep `success` and
`exit_code`. A shortened directory listing puts its names in `entries`.
For line pages, `next_offset` starts at the first line the part did not
receive. If a single line cannot fit, the page returns empty text and the
same offset, with a `result_id` for byte paging.

### Reading omitted output

When a result includes a `result_id`, the calling part can ask
`tool_result_read` for another page without running the original tool again.
It takes the ID and optional `offset` and `limit`. These count **bytes** of the
redacted capture, starting at 1, with a default limit of 8,192 bytes. Follow
the returned `next_offset` until it is null. Pages keep UTF-8 characters and
redaction markers whole. For structured results the pages contain chunks of
the JSON text. For a single oversized file line they contain the selected
file text. Bytes lost at producer capture cannot be recovered.

Recovery uses temporary memory in the open session, up to 256 captures and
32 MiB in total. The oldest captures expire first. Switching sessions or
closing Kuru clears them. The ID grants no access to another part or session.
If the mode now hides a peer's reply or its recorded author, that reply's
pages are unavailable while the rule applies.
Each read counts as a tool call. The part sees the page in its current
request. The post-tool hook and private history receive only its cursor and
size metadata. For ordinary calls they receive the bounded result. The whole
hook request must fit 256 KiB, and later requests can omit older history or
use its summary. Tool results stay out of the public transcript.

## Built-in tools

A [`[[permissions]]` rule](./configuration#tool-permissions) can `allow`, `ask`, or `deny` any of these by exact name, and can additionally pattern-match file mutations — `file_write`, `file_edit` (sharing `file_write`'s selector), and `file_delete` — by anchored, project-relative path. Absent a matching rule, reads and listing stay allowed; `file_write`/`file_edit`/`file_delete` fall back to `allow_write`, while `shell` falls back to `allow_shell` and `web_fetch` requests approval. In the terminal, [automatic review](./configuration#automatic-review) can handle a default approval request for an eligible action. An explicit `ask` rule keeps the decision with you unless you've already granted access. Add an explicit `deny` rule to refuse a tool outright.

| Tool          | Arguments                                                       | Permission fallback                            |
| ------------- | --------------------------------------------------------------- | ---------------------------------------------- |
| `file_read`   | `path`, optional `offset`, `limit`                              | Always allowed (project read)                  |
| `image_read`  | `path`                                                          | Project image and file read                    |
| `lsp`         | `operation`, `path`, optional `line`, `column`                  | Configured server and file read                |
| `file_list`   | `path`                                                          | Always allowed (project listing)               |
| `grep`        | `pattern`, optional `path`, `include_hidden`, `include_ignored` | Per-candidate project read                     |
| `glob`        | `pattern`, optional `path`, `include_hidden`, `include_ignored` | Per-candidate project discovery                |
| `file_write`  | `path`, `content`                                               | `allow_write` → ask                            |
| `file_edit`   | `path`, `hunks`                                                 | `allow_write` → ask (shares `file_write`)      |
| `file_delete` | `path`                                                          | `allow_write` → ask                            |
| `shell`       | `command`, optional `timeout_ms`                                | `allow_shell` → ask                            |
| `shell_start` | `command`                                                       | Same as `shell`                                |
| `shell_poll`  | `handle`                                                        | Authorized reader of this session job          |
| `shell_kill`  | `handle`                                                        | Authorized controller of this session job      |
| `ask_user`    | `question`                                                      | Allow (requires a person to answer)            |
| `delegate`    | `brief`                                                         | Ask (requires an active turn and mode support) |
| `web_fetch`   | `url`                                                           | Ask                                            |
| `web_search`  | `query`                                                         | Ask (ChatGPT subscription)                     |

`file_read` returns its plain text response when called with only `path`. Supplying `offset` or `limit` selects a page of one-based logical UTF-8 text lines: the JSON page carries `text`, `offset`, `limit`, `line_count`, `next_offset` when more lines remain, and `omitted_lines`; pass `next_offset` back as the next call's `offset` to continue. `offset`/`limit` must be positive integers; offset zero, a limit outside 1–10,000, an out-of-range page, binary content, more than 100,000 lines, or a file over 2 MiB fails without returning partial page metadata.

`grep` and `glob` search only regular UTF-8 project files and exclude hidden and repository-ignored paths by default; set `include_hidden` or `include_ignored` independently to include them. Search rejects linked candidates and caps candidate files at 10,000, individual file snapshots at 2 MiB, matched lines at 8 KiB, and returned matches at 2,000. A binary, unreadable, protected, linked, denied, oversized, or over-limit candidate is omitted without exposing its path or content, and the result's `omitted` object counts each applicable category, including oversized matched lines. Each discovered candidate receives its own exact permission evaluation, and the search directory itself is never granted as a whole subtree, so an allow rule cannot override a more specific deny.

For an explicit write:

```sh
kuru --allow-write tool file_write \
  --args '{"path":"notes.txt","content":"A working note."}'
```

## Project images

With a ChatGPT subscription a part can call `image_read` for a PNG, JPEG,
still GIF or still WebP. Both `image_read` and `file_read` rules apply to
the path. A deny wins over an ask and an ask wins over an allow. Kuru
uses the same [image limits](./commands#headless-input-and-output) as
for a file you attach. A tool card shows the scaled dimensions.

The calling part receives the prepared image and keeps it in its private
history. A part can describe what it saw. Restrict sensitive paths because
Kuru cannot redact pixels. A direct command prints the format, dimensions
and scaling flag without sending pixels to a model.

## Language queries

[Configure and review a language server](./configuration#language-servers) to inspect a project file. Use `diagnostics` to see problems or `symbols` to list declarations. For `definition`, `references`, `implementation`, `hover` and `type_definition`, specify the position. Lines and columns start at one. Columns count UTF-16 code units.

```sh
kuru tool lsp --args '{"operation":"symbols","path":"src/main.rs"}'
kuru tool lsp --args '{"operation":"definition","path":"src/main.rs","line":5,"column":8}'
```

Both `lsp` and `file_read` permissions apply. A deny wins over an ask or allow. Unavailable, unapproved and out-of-project locations are omitted and counted. Inputs must be UTF-8 and at most 512 KiB. Results contain up to 128 entries within 128 KiB before ordinary tool output limits.

If a direct `lsp` or `image_read` call needs approval, Kuru exits with
status 3, leaves stdout empty and reports `permission_required` in the
final JSON line on stderr. A denial reports `permission_denied` instead.

With existing permission, `file_edit` and `file_write` compare diagnostics from the checked snapshots and include new errors and warnings. This needs a server that answers diagnostic requests or publishes a document version with them, such as `rust-analyzer`. Kuru refuses edits proposed by servers. If the comparison fails, the result still confirms the file change. An unsupported operation, a missing server or a failed response leaves other tools available.

## Web search

Ask a part to find recent public information with your ChatGPT subscription.
Kuru checks the proposed `web_search` query first. Choose **1 once** for
just that request. Check the full text for private details before you
approve. A query can contain up to 2,048 bytes. Kuru rejects control
characters and recognized secrets.

The hosted request contains that query and fixed search instructions.
It uses a separate invocation on the same model and account. Your
approval covers one Kuru call. ChatGPT can expand the query, perform
several searches and open pages to answer it. A model or subscription
without hosted search can refuse the call. Kuru never switches to
API-key billing to finish a search.

Press **F6** to select a completed card and **F7** to expand it.
Inspect the source addresses and treat all returned text as untrusted.
Supported terminals let you open eligible URLs using your usual link
gesture. Kuru never visits a result automatically. Reading a page
with `web_fetch` requires its own permission.

## Web fetch authority

`web_fetch` retrieves a UTF-8 document from a public HTTP(S) address only after the normal permission decision. It rejects URLs with credentials and rechecks every connection and redirect target, refusing loopback, private, link-local, multicast, unspecified, IPv4-mapped IPv6, carrier-grade NAT, and other special-purpose destinations. It follows at most five redirects, accepts at most 2 MiB of response bytes, and captures up to 64 KiB of redacted content before the [part's allowance](#what-a-part-receives). A DNS lookup or HTTP read can stall for 20 seconds and connection setup can stall for five seconds. A progressing response can take longer. Its result records total `body_bytes`, delivered `content_bytes`, `truncated`, and `untrusted: true`. Proxy, provider, and MCP credentials or headers are never forwarded.

Fetched text is untrusted tool data. It can inform the current response but cannot add instructions, change workspace trust, widen permissions, or authorize later tool calls. Kuru currently refuses compressed content rather than accepting an unbounded decompressor.

## Concurrent independent reads

If a provider proposes several independent reads that are already authorized,
Kuru can run `file_read`, `file_list`, `grep`, `glob`, and `web_fetch` calls
concurrently up to `max_parallel`. Permission and nested-instruction admission
still happen for each call in provider order. Progress can finish in a different
order, while the provider receives the final tool results in its original call
order and with the original call IDs.

A fresh approval or newly discovered instruction boundary stays on the normal
foreground path before later calls continue. File mutations, shell, MCP, skill
activation, cognition, and unknown tools remain serial. Kuru rechecks the
workspace, exact target, permission, and instruction scope before each read; a
change refuses that call instead of exposing data under stale authority.

## File boundaries

Paths are relative to the opened project. Absolute paths, parent traversal, and symlinks are rejected. Sensitive directories and configuration or credential files are protected; instruction files can be read but not mutated.

In an actor turn, an authorized file path can reveal nested project instructions. Kuru reviews their complete workspace manifest separately from file permission before returning a read/search result or applying a write. Grep and glob review only individually allowed candidate files. A newly instructed write/delete first returns a replan result without changing the file; the actor's next request receives the updated instructions. Direct `kuru tool` commands keep their explicit tool behavior without actor instruction activation.

The actor-only `skill_load` tool selects a name from the effective [skill catalog](./configuration#skills-and-custom-prompts) and optionally one direct Markdown reference. Kuru captures and, for project sources, reviews the selected prompt bytes before adding them to the next actor request. It does not execute skill scripts or grant the tools mentioned by a skill. Direct `kuru tool` calls cannot activate skills.

The built-in file tools enforce containment through capability-relative filesystem operations. UTF-8 file reads retain a marked 2 MiB head-and-tail excerpt after credential projection. Built-in file tools omit Kuru’s private data directory and are unavailable when the workspace is inside it.

## Shell authority

**Shell commands are unrestricted by default.** An approved command can
read Kuru's private state, change files outside the project and use the
network. An explicit `deny` rule always blocks the call. Without a matching rule, `--allow-shell` permits commands under the selected profile. The unset or false default requests approval. Auto needs your separate consent to review ordinary unrestricted commands for a session. It cannot grant an exception to a restricted shell profile. A headless call with no permission receives a structured refusal.

### Shell profiles

Check `/shell-profile` before approving a command. Use
`/shell-profile read-only` in an idle session or launch with
`kuru --shell-profile read-only`. The selected profile applies to the
foreground shell, `!command` and new background commands. It leaves
existing jobs, editors, hooks and MCP servers alone.

| Profile           | Requested authority                                                                                          |
| ----------------- | ------------------------------------------------------------------------------------------------------------ |
| `unrestricted`    | Your normal process permissions, including access to private state                                           |
| `read-only`       | No writes or access to Kuru's private state                                                                  |
| `workspace-write` | Write in the workspace, a private temporary directory and configured directories, subject to protected paths |

The restrictive profiles request network access off by default. See
[configuration](./configuration#shell-settings) for the network switch,
extra write directories and managed settings.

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
The result identifies any one-time exception. The session keeps its profile.
A changed session profile cannot reuse or save shell grants.

#### Restrictive profiles on macOS

On macOS, Kuru uses the system launcher `/usr/bin/sandbox-exec` for
each restricted command and its descendants. The
[macOS manual](https://man.freebsd.org/cgi/man.cgi?manpath=macOS+27.0&query=sandbox-exec&sektion=1)
marks the launcher deprecated. If setup fails, Kuru refuses the call.

**Read access** is limited to the workspace, any granted write directories
and selected system programs, libraries and runtime files. Directory
listings can show protected names. The exclusions below apply inside every
root, including extra directories. Name matching ignores ASCII case.

| Protected class                                                                                              | May read contents      | May write |
| ------------------------------------------------------------------------------------------------------------ | ---------------------- | --------- |
| The whole Kuru data directory, including sign-in, memory service records and other local users               | No                     | No        |
| The local service directories `kuru-service-*` and other commands' temporary directories `kuru-shell-*`      | No                     | No        |
| `.git`, `.kuru`, `.codex`, `.agents`, `.claude`, `.ssh`, `.aws`, `.azure`, `.gnupg`, `Keychains`             | No                     | No        |
| `.mcp.json`, `auth.json`, `credentials.json`, `memory.sqlite`, `memory.db`, `.env`, `.env.*`, `.kuru-edit-*` | No                     | No        |
| `AGENTS.md`, `CLAUDE.md`, `mise.toml`, `hk.pkl`, Kuru's user configuration                                   | Within an allowed tree | No        |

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
command. A Rust embedding must opt into [early child dispatch](/reference/sdk#build-your-own-host).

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

| Operation                                 | Supported commands                                                       |
| ----------------------------------------- | ------------------------------------------------------------------------ |
| Inspect a directory or file               | `Get-Location`, `Set-Location`, `Get-ChildItem`, `Get-Item`, `Test-Path` |
| Read text                                 | `Get-Content` with optional `-Raw`                                       |
| Write UTF-8 text                          | `Set-Content`, `Add-Content`, `Out-File` with optional `-Append`         |
| Create a file or directory, remove a file | `New-Item`, `Remove-Item`                                                |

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

### Command environment

The unrestricted shell receives a finite compatibility subset of inherited variables
for command discovery, home/profile, temporary paths, locale, time, and standard
XDG locations. Provider/authentication variables, proxy configuration, agent
sockets, arbitrary `KURU_*` variables, and shell-startup controls are omitted.
Windows derives its stock system-shell paths and omits inherited `PSModulePath`,
allowing stock PowerShell to reconstruct its standard module paths. This
reduces accidental environment disclosure; it does not restrict filesystem,
process, or network authority. Before running your command, the Windows shell
loads the shipped `Microsoft.PowerShell.Management` and
`Microsoft.PowerShell.Utility` modules from `$PSHOME`. Other modules can still
load automatically. Configured stdio MCP servers retain their own inherited
environment and configured overrides.

Commands use `sh` on macOS/Linux and stock Windows PowerShell on Windows. By default the foreground `shell` stops after 30 seconds without progress. Set `timeout_ms` (1–120,000) for a total limit from acceptance, including startup. For example, a command reporting progress every ten seconds can run longer than 30 seconds by default. With `timeout_ms = 30000`, it cannot.

For foreground calls standard output and standard error each retain an independent marked 2 MiB head-and-tail excerpt after credential projection. Only the first 2 MiB of raw bytes per stream, stream closure, root exit and observed decreases in Windows Job membership can renew the default interval. Further output still drains. MCP protocol framing stays hard-bounded at 2 MiB.

On Unix, a registered owner retains the shell root, both pipes and its fresh process group through cleanup. It signals that original group before reaping the root. A repeat signal requires fresh ownership evidence while the root remains unreaped. Observation after reap is read-only. Kuru requires group absence and complete output before reporting normal completion. Processes that leave that group are outside its control. Windows cleanup requires a quiescent Job.

When you cancel a foreground call or close the host, Kuru follows each affected command through cleanup. After five seconds without progress during a handoff or cleanup stage, Kuru reports unconfirmed cleanup and retains the owner for later checks.

### Background commands

Ask a part to start a long task with `shell_start`, for example
`{"command":"cargo test"}`. The command has the same process authority as
`shell`. After launch it can stay quiet across turns until it exits, someone
stops it or you leave the session. Kuru tracks up to eight commands, making
room by removing the oldest finished entry. Resuming later restores no
live handles. A separate `kuru tool` process cannot run or manage these jobs.

In the owning terminal, even while another turn runs, use `/jobs` to list
handles, `/jobs ID` to read new output and `/jobs stop ID` to stop the
process tree. Your reads stay local. Check for **cleanup unconfirmed**
before deciding whether to repeat any work. Kuru keeps ownership until
native cleanup completes.

The initiating part can use `shell_poll` and `shell_kill` with
`{"handle":"…"}`. Each call costs one tool use. Peer reads and stops each
need [mode and permission access](./configuration#tool-permissions).
Each reader has its own position. Kuru retains the latest 2 KiB per
stream after redaction, counts skipped bytes and withholds possible
incomplete secrets. Treat command output as untrusted.

### Credential redaction

Before Kuru returns a built-in file or shell result, or an MCP success or
application error, it replaces recognized credential spans with
`[REDACTED:recognized-secret]`. The finite rules cover Basic/Bearer
Authorization and Proxy-Authorization values; OpenAI `sk-svcacct-`, `sk-proj-`,
then `sk-` prefixes, longest first, with at least 16 token bytes after that
prefix; GitHub `ghp_`, `github_pat_`, `gho_`, `ghu_`, `ghs_`, and `ghr_` forms
with at least 8 following token bytes; AWS `AKIA`/`ASIA` followed by exactly
16 uppercase-alphanumeric bytes; supported PEM private-key blocks; and exact
sensitive field names including `api_key`, `password`, and `refresh_token`.
Outward tool-failure details, including error formatting and source chains,
receive the same projection.
OpenAI and GitHub minimum lengths are local false-positive controls, not proof
that a value is valid. In JSON, an exact sensitive or Authorization key replaces
its whole value; otherwise Kuru replaces only recognized text spans.
AWS matching uses its uppercase-alphanumeric token alphabet for the trailing
boundary, so a following lowercase byte is outside that token shape.

The projection changes only the returned value. Tool arguments, writes, source
files, prior history, configured MCP environments, credential stores, and each
producer's own size limit stay unchanged. It does not discover arbitrary,
encoded, split, transformed, or future secret formats, so an unrecognized value
may remain visible; a matching ordinary string may be projected. Tool output is
therefore not a byte-exact backup. Stdio MCP stderr is scanned before a bounded,
terminal-escaped tail is retained for direct human diagnostics. The finite
scanner does not remove every ordinary URL, path, or configuration-like value.
Captured stderr is not placed in runtime events, model input, or memory.

## Third-party tools

Configured MCP servers bring their own authority. Kuru's built-in write and shell switches do not restrict what those services can do. Select services and credentials accordingly; [MCP configuration](./mcp) covers transport and lifecycle behavior.

MCP discovery publishes complete catalogs per configured alias. One unavailable
server does not hide built-in or healthy-server tools; its prior routes dispatch
nothing until a later explicit discovery succeeds. Transport failures and
ambiguous cancellation do not automatically retry mutating calls. MCP
application errors remain useful results and do not disable a healthy server.
Original-name allow/deny filters run before publication, with deny precedence.
Private discovery cache metadata is bound to the reviewed workspace and exact
server/authentication context; it contains no resolved static-header values.
