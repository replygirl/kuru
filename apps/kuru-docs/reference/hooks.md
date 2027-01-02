# Lifecycle hooks

A hook is a command Kuru starts once for an event. It reads one JSON request from standard input, writes one decision to standard output and exits. Use a pre-tool hook to review a proposed call or a post-tool hook to leave a private note about the result.

Hook commands run in the reviewed project directory with your filesystem, process and network authority. Kuru supplies a limited environment without provider credentials. A hook can still read files under your account, and its input can contain private text. Review the command and its arguments before granting [workspace trust](./configuration#workspace-trust).

## Try a hook

Add the example for your platform to your [configuration](./configuration). Both entries refuse an actor's `file_delete` call. Other calls skip this command. This protects just that tool. A shell command, an external service or a direct `kuru tool` invocation has separate authority.

<!-- @include: ./configuration.md#choose-file -->

### POSIX shell

```toml
[[hooks.pre_tool]]
matcher = { tool = "file_delete" }
command = "/bin/sh"
args = [
  "-c",
  '''
IFS= read -r request || exit 1
printf '%s\n' '{"decision":"deny","reason":"Delete files manually after review."}'
''',
]
```

### Stock Windows PowerShell

Adjust the absolute executable path if Windows is installed elsewhere. A cold PowerShell start can take more than the default five seconds.

```toml
[[hooks.pre_tool]]
matcher = { tool = "file_delete" }
command = 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe'
timeout_ms = 30000
args = [
  "-NoLogo",
  "-NoProfile",
  "-NonInteractive",
  "-Command",
  '''
$null = [Console]::In.ReadToEnd()
[Console]::Out.WriteLine('{"decision":"deny","reason":"Delete files manually after review."}')
''',
]
```

These examples drain the request and return a fixed decision because the matcher already identifies the tool. For a decision based on input, use a JSON parser. Never evaluate request text as a command. Kuru passes `args` directly to the program. The examples explicitly select their interpreter.

## Select tools

Only `pre_tool` and `post_tool` accept a `matcher` table. Omit it to run for every call reaching that event, including MCP calls.

| Matcher                                 | Calls selected                                                                                   |
| --------------------------------------- | ------------------------------------------------------------------------------------------------ |
| `{ tool = "file_edit" }`                | Exactly `file_edit`, even though its permission selector is shared with `file_write`             |
| `{ tool = "file_*" }`                   | Non-MCP names beginning with `file_`                                                             |
| `{ tool = "*" }`                        | Every non-MCP tool, including cognitive calls and `dream_suggest`                                |
| `{ alias = "repo", tool = "search_?" }` | The `repo` MCP server's original names beginning with `search_` and ending in one more character |
| `{ alias = "repo", tool = "*" }`        | Every tool on the configured MCP server `repo`                                                   |

The required `tool` pattern matches the entire name, case-sensitively. As in [MCP filters](./mcp), `*` matches zero or more characters and `?` matches one. Use 1–256 characters including at least one non-whitespace character. Controls, brackets and braces are invalid. The optional `alias` must exactly name a configured server. MCP matching uses the original name, never the provider's hash. Use [permission rules](./configuration#tool-permissions) for path restrictions.

Kuru skips nonmatching entries before starting a process or spending any hook budget. They produce no observation. Other entries keep their one-based positions in the original array. Changing a repository-provided command, matcher, order or limit changes the reviewed authority.

## Request format

Kuru writes one UTF-8 JSON object, a newline, then closes stdin. The version 1 request below shows a pre-tool call to an MCP server.

```json
{
  "format": 1,
  "event": "pre_tool",
  "invocation_id": "invocation-1",
  "actor": "peer-1",
  "turn_id": "turn-1",
  "call_id": "call-1",
  "mcp": { "kind": "mcp", "alias": "repo", "tool": "search_a" },
  "payload": {
    "name": "mcp_0123456789abcdef0123456789abcdef",
    "arguments": { "query": "docs" }
  }
}
```

Treat the IDs as opaque. `actor` is `pool` for `pre_turn` and the relevant actor ID otherwise. `call_id` is `null` outside tool events. Standalone dream calls have a `null` `turn_id`. Only a tool resolved from the offered MCP catalog has the top-level `mcp` field, on both pre and post requests.

| Event              | Fields inside `payload`                                                                                                                               |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pre_turn`         | `input` is the pending user text.                                                                                                                     |
| `pre_tool`         | `name` is the proposed tool name. `arguments` is its argument object.                                                                                 |
| `speaker_selected` | `speaker` is the validated selection. `reason` is the selection reason.                                                                               |
| `post_tool`        | `name` and `arguments` identify the call. `result` is a string with recognized credentials redacted, bounded to 8,192 bytes. `is_error` is a boolean. |
| `post_turn`        | `answer` is the settled text. `outcome` is `"text"` or `"empty"`.                                                                                     |

## Decisions and ordering

Exit successfully and write exactly one UTF-8 JSON object to stdout. Whitespace around the object is fine. Extra fields, logs or a second object on stdout fail the hook.

| Events                   | Example decision                                                                       | Effect                                                                                  |
| ------------------------ | -------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| `pre_turn`, `pre_tool`   | `{"decision":"allow"}`                                                                 | Continue with the current value.                                                        |
| `pre_turn`, `pre_tool`   | `{"decision":"deny","reason":"Review required"}`                                       | Stop the chain and refuse this dispatch. The reason is optional.                        |
| `pre_turn`               | `{"decision":"rewrite","value":{"input":"Summarize the diff"}}`                        | Replace the input with nonblank text of at most 131,072 bytes.                          |
| `pre_tool`               | `{"decision":"rewrite","value":{"name":"file_read","arguments":{"path":"README.md"}}}` | Replace the arguments of the proposed `file_read` call.                                 |
| `speaker_selected`       | `{"decision":"observe"}`                                                               | Continue with the selected speaker.                                                     |
| `speaker_selected`       | `{"decision":"stop","reason":"Pause here"}`                                            | Stop before speaking. The reason is optional. A hook cannot select a different speaker. |
| `post_tool`, `post_turn` | `{"decision":"observe"}`                                                               | Keep the settled result.                                                                |
| `post_tool`, `post_turn` | `{"decision":"annotate","annotation":"Check the generated files."}`                    | Save a separate private annotation for the actor.                                       |

Commands run in declaration order within each event. A rewrite supplies the complete next `payload` to the following command. For tools, copy `payload.name` exactly, including the `mcp_…` name for MCP calls. Only `arguments` may change. Keep the top-level `mcp` metadata out of `value`. Every rewrite must still fit in a request. Kuru checks the final proposal against the offered tools, schema, budgets, workspace roots, instructions and permissions. A hook cannot grant permission.

A pre-turn rewrite changes the text sent to providers, including later context, resumes and forks. The public transcript keeps the original. Separate private records preserve rewrite provenance. Post-tool annotations can enter the actor's next request alongside the unchanged receipt. Post-turn annotations are eligible for later context. Context limits can omit annotations, and none begin a new turn.

Configured tool hooks can see [personal profile](../concepts/memory#personal-profile) arguments, including rewritten wording. For `remember_profile`, Kuru records hook outcomes and withholds free-form denial reasons and post-tool annotations from project history. A hook can still copy its input outside Kuru.

The same rules apply to `memory_search`. Configured hooks can see the
query or source token and rewrite arguments. A post-tool hook receives
a private receipt with no retrieved text.

For a directed `exchange`, both tool hooks receive an empty `arguments`
object. The post hook gets only the private marker and error flag.
The pre hook can allow or deny contact. Changing the empty object
refuses the call. Kuru retains the outcomes and discards free-form
denial and annotation text for this action.

Post hooks for parallel reads can overlap and finish in different orders. Kuru rejoins the results in call order. A standalone dream runs only tool events for its `dream_suggest` calls. Dream annotations stay with the candidate and disappear on abandonment. Conversations through `run`, `serve` and the terminal support all five events. Inspection commands and direct `kuru tool` calls run none.

## Limits and failures

Each event accepts up to 16 commands. A command and each of its up to 64 arguments are limited to 4,096 bytes each. Later configuration layers replace the complete array for that event.

| Setting                        | Default | Range                                          |
| ------------------------------ | ------- | ---------------------------------------------- |
| Per-command `timeout_ms`       | Omitted | 1–120,000 ms                                   |
| Per-command `max_output_bytes` | 65,536  | 1–262,144 stdout bytes                         |
| `hooks.max_invocations`        | 256     | 1–1,024 commands per operation                 |
| `hooks.max_total_ms`           | Omitted | 1–600,000 ms of active hook time per operation |
| `hooks.max_annotation_bytes`   | 262,144 | 1–1,048,576 projected bytes per operation      |

Each request is limited to 256 KiB and stderr to 64 KiB. Kuru redacts recognized credentials and escapes control characters in reasons and annotations. A reason may be up to 4 KiB before projection and 8 KiB after. A single annotation may be up to 16 KiB both before and after projection.

By default a command can continue as long as it makes progress. Five seconds of silence fails the hook. Bounded request writes, bounded stdout or stderr reads, stream closure and native exit count as progress. An explicit `timeout_ms` sets a total limit instead, even when set to 5,000. An escaped writer that keeps a pipe open through five seconds of silence fails the hook. Kuru discards incomplete responses.

Set `hooks.max_total_ms` to limit active hook time across the operation. Overlapping commands spend shared wall time once. Cleanup counts toward that time. Inference and ordinary tool execution do not. Kuru owns the hook process tree through completion and cancellation. It reports a stalled launch or cleanup and retains ownership until confirmation. A nested Kuru process inheriting `KURU_INTERNAL_LIFECYCLE_HOOK_ORIGIN=1` reports matching hooks as `suppressed` without launching them.

Malformed output, the wrong decision for the event, a failed exit, a timeout or an exceeded limit fails the hook. A failed pre or speaker hook stops dispatch. A refused tool call still has a receipt. A post failure is reported separately and later post hooks continue. It cannot undo settled work. Hook observations report the event, configured position, correlation IDs and outcome. They omit command text, payloads and response bodies.

Completed exact retries return the stored outcome without rerunning hooks. An explicit retry of an unfinished turn can run its pre hooks again. Make any external effects safe to repeat.
