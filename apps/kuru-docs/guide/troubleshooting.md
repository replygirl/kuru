# Troubleshooting

Start with `kuru doctor` in the affected project. For the same local
observations with stable condition names, run `kuru doctor --json`.
The report omits credentials, account identifiers, configuration values,
private paths, memory rows and provider error text.

## Report states and exit codes

A healthy check passed locally. A route may be unselected or unconfigured.
An unverified check lacks evidence. A problem needs attention and takes
precedence over unverified checks.

| Exit code | What to do                                                                                                                              |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `0`       | No local action indicated. If a request still fails, [check the selected route](#sign-in-and-models).                                   |
| `1`       | The workspace or data directory could not be resolved. [Check the launch directory](#configuration-and-workspace-trust).                |
| `2`       | A check is unverified. Review [trust](#configuration-and-workspace-trust) or [cold memory](#project-memory) before drawing conclusions. |
| `3`       | A local problem was found. Follow the condition below, correct it and run the check again.                                              |

## Sign-in and models

- **No Kuru sign-in is stored** (`signed_out`). For ChatGPT, run `kuru login`
  and complete the browser flow. If you use the API route, this check can
  be informational. Keep credentials in their own application. See
  [ChatGPT sign-in](./authentication#sign-in-with-chatgpt).
- **The selected environment variable is absent or empty** (`route_key_absent`).
  Set the variable for the process that starts Kuru. Keep keys out of
  project files and diagnostic messages. See the
  [Responses route](./authentication#use-the-responses-api).
- **A model or effort is missing.** `credentials_present` and
  `route_variable_present` establish local presence only. `route_not_selected`
  means the Responses route is inactive. Check the intended provider,
  then use `kuru models` to fetch its live [catalog](./authentication#discover-models-and-effort).
  Choose an advertised identifier. Avoid switching routes to work around a
  sign-in failure.

## Configuration and workspace trust

- **Kuru cannot resolve the workspace or data directory** (`invocation_invalid`).
  Start from an existing project directory and confirm your account can
  access the intended [data location](../concepts/data-privacy). Keep the
  original store in place.
- **Configuration is invalid or unreadable** (`configuration_invalid`,
  `configuration_unreadable`). Check the file's syntax, access and
  [layer precedence](../reference/configuration#precedence). Correct the
  relevant layer and retry without sharing secrets. `configuration_valid`
  means local parsing and validation succeeded.
- **A workspace requests approval again** (`unapproved`, `approval_changed`,
  `approval_invalid`). An approval may be missing, invalid or bound to
  different settings. Inspect `kuru trust status` and review the root and
  changes before granting anything. `route_unverified` can mean a
  repository-selected key variable awaits this review. `approved` and
  `approval_not_required` need no additional workspace decision. See
  [workspace trust](../reference/configuration#workspace-trust).

## A tool is refused

A deny rule takes precedence over a saved grant. Protected paths and links
can also be refused. Check the exact tool and target against
[tool permissions](../reference/configuration#tool-permissions) and
[file boundaries](../reference/tools#file-boundaries). An instruction review
and a tool approval answer different questions. Avoid granting broad shell
access to work around a file refusal.

## A session is busy or a retry is refused

- **Resume or continue refuses the session.** Another instance may own it
  or still be cleaning up. Return to that instance, let it finish or choose
  a different [session](../concepts/sessions#resume-a-conversation). Never
  delete a held lock or stop a process based on a PID or port.
- **Retry is unsafe.** A previous attempt may already have dispatched a tool
  or reached a provider. Inspect the recorded outcome and any external
  changes. Send a fresh request only if you intend new work. An interruption
  marker does not establish rollback. See [retry rules](../concepts/sessions#retry-the-last-submitted-turn).

## Project memory

- **No project memory yet** (`not_initialized`). Open the project normally
  when you want to create memory. The doctor leaves a fresh project untouched.
- **Cold database health was not checked** (`cold_health_unchecked`).
  A closed database stays closed. Open the project normally if you want to
  use it. `live_owner_checked` means an existing owner answered a read-only
  check. Neither result establishes the integrity of every revision.
- **The local check could not be completed** (`inspection_unavailable`).
  Let in-progress startup or shutdown finish, confirm access to the directory
  and retry. Preserve the store if this persists.
- **Project activation metadata is invalid** (`activation_invalid`). Keep
  the store and backups intact. Check the [storage and recovery
  guidance](../concepts/memory#local-storage) before changing anything.
  The doctor cannot repair or recreate the store.
- **Memory needs a newer Kuru** (`newer_memory_schema`). Compare the stored
  and supported versions in the refusal. [Update Kuru](./installation#update-deliberately)
  and reopen the same project. The older build leaves it unchanged. Keep the
  files and backups intact. A doctor check can detect this through a running
  service without opening a cold database.

## MCP tools are missing or stale

Cached metadata can remain visible when a server is unavailable. Check the
alias, transport and authorization in [MCP configuration](../reference/mcp).
Restore connectivity and inspect the live catalog before trying again.
A cached entry grants no authority. Check for effects before resubmitting
a call whose result was lost.

## Installation and updates

- **An update is unavailable or refused.** Check your target and which
  installer owns the executable. Use that manager's [update procedure](./installation#update-deliberately).
  Avoid overwriting a managed installation with a different installer.
- **The embedded archive does not match its target catalog** (`payload_invalid`).
  Reinstall the matching archive from a [verified release](./installation#release-archives-and-mirrors).
  Keep project data intact. `payload_consistent` checks the embedded engine's
  length and digest only. It cannot authenticate the entire executable.

## The terminal looks wrong

For missing colors, check `NO_COLOR`, the active theme and the terminal's
advertised capabilities. If controls disappear, widen the pane. Very small
terminals prioritize the draft. On Windows pasted text can arrive as
keystrokes, so review it before submitting. Avoid changing memory or
credentials to diagnose display problems. See [terminal presentation](../reference/configuration#terminal-presentation)
and [terminal keys](../reference/commands#terminal-keys).
