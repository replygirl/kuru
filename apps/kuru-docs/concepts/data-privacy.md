# Data and privacy

Kuru's local data directory holds project memory and the private state that identifies its ChatGPT sign-in. On macOS and Linux, the default is `~/.local/share/kuru` unless `XDG_DATA_HOME` is set. On Windows it is `%LOCALAPPDATA%\kuru`, falling back to `%USERPROFILE%\AppData\Local\kuru` when needed. `--data-dir` or `KURU_DATA_DIR` selects another location. Keep this directory private. Built-in file tools and automatic configuration and prompt discovery exclude it.

Each canonical project has its own managed memory beneath `memory/<project-hash>/`. The bundled Dolt runtime cache is under `tools/dolt` by default.

Kuru keeps [ChatGPT tokens](/guide/authentication#where-your-sign-in-is-kept) in the operating system credential store. The private `auth/openai` directory holds a nonsecret binding, or the tokens themselves when the host lacks a credential service. Earlier file copies may also contain tokens. Kuru never imports other applications' logins. API connections that require keys read them from the configured environment variables. Store only the variable names in configuration.

Chat and notes do not expire automatically. `kuru memory forget` removes one selected active note while retaining older revisions. `kuru memory purge --yes` removes the selected project's managed current memory and revisions after confirmation. It retains original/shared legacy input, exports, backups, other projects, and the engine cache. Neither operation promises secure erasure from physical storage or copies outside Kuru's managed project store.

The doctor never prints credentials, account identifiers, configuration values, private paths, or memory rows. Plain `kuru doctor` checks local evidence, including whether the first configured key is present or the selected connection is set up without a key. Explicit `--online` may send credentials to the selected provider to list models and separately requests the public release manifest without credentials. Neither operation refreshes sign-in or sends a prompt. A memory result from a live owner is a bounded read-only status check. Cold SQL health may remain unverified.

Per-project [sealing](./memory#seal-project-memory) is optional. It encrypts memory text and derived content in the selected project and subsequent native backups. IDs, times, sizes, kinds and revision relationships stay readable. The directory recovery key can reopen those backups. Keep it separate from your data. Exports, preceding backups, legacy SQLite input, personal memory, diagnostics, sign-in state and tool caches remain outside this protection. Use operating system account and storage controls for the whole directory.

In [plain mode](../reference/commands#read-chat-in-scrollback), your terminal
can retain private reviews and sign-in prompts alongside chat. A project
purge leaves terminal scrollback and logs untouched.

See [Parts, relationships & memory](./memory) for project histories, exports, and deletion controls, and [Configuration](../reference/configuration) for precedence and route settings.

## Where a request goes

- A model request can include instructions, your prompt, selected memories,
  images and tool results. [Part assignments and fallbacks](../guide/authentication#can-a-request-go-to-another-provider)
  can send context to more than one service in a turn. Check the recipient
  before [approving a destination](../guide/authentication#review-a-destination).
- [Local dictation](../reference/commands#dictate-a-draft-or-hear-an-answer)
  transcribes on your machine. ChatGPT dictation uploads the recording.
  In either case you can edit the resulting draft before you send it.
- With [messaging accounts](../reference/commands#messaging-accounts), the
  platform can see messages, attachments and replies. [Voice messages](../reference/commands#voice-messages)
  already pass through that platform. When enabled, Kuru transcribes them
  locally and submits the words immediately.
- [Tools](../reference/tools), external agents, configured servers and
  update checks can also contact other systems.

## Local user profiles

If two people share a machine, each can use Kuru in the same project with
their own conversations and sign-in. Check the **User** label at the top of
the terminal or run `kuru profiles` to see the selected user and directories.

```sh
kuru profiles
kuru --profile robin
kuru profiles use robin
kuru --profile default sessions
kuru profiles use default
```

`--profile robin` selects Robin for one launch. `profiles use robin` remembers
that choice for future launches, leaving open terminals alone. Choose 1–32
lowercase ASCII letters, digits or hyphens, starting with a letter. Your
existing data and settings stay at their original paths under `default`.
There is no migration or setup step. If Kuru cannot read your saved choice,
select a user explicitly or use `kuru profiles use default` to reset it.

For Robin, Kuru adds `kuru.ids/u-robin` to both the data directory and the
[personal settings directory](../reference/configuration#precedence).
Use the same base with `--data-dir` or `KURU_DATA_DIR` across commands.
For a follow-up command, keep the selected `--profile`. When a purge
instruction ends in `--data-dir`, append the same directory you used
before. Kuru leaves its value out of the message for privacy.
Sign in as that user with `kuru --profile robin login`. Each user keeps
separate sessions, forks, project and personal memory, sign-in, approvals,
workspace trust, preferences and personal settings. Forget and purge apply
within the selected user. `/profile` changes how the conversation runs.
`/personal` controls the use of that user's personal memory in a project.

**Anyone with access to the same operating system account can select any
user or open the files.** There is no password or lock between profiles.
Workspace files, including `.kuru/config.local.toml`, remain shared.
Managed settings still apply, and environment variables can supply the same
API key to multiple users. Shell commands and approved programs can use
your operating system permissions. For access control, use separate
operating system accounts.
