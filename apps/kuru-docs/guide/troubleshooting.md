# Troubleshooting

Start with `kuru doctor` in the affected project. For the same local
observations with stable condition names, run `kuru doctor --json`.
The report omits credentials, account identifiers, configuration values,
private paths, memory rows and provider error text.

## Report states and exit codes

A healthy check passed. A route may be unselected or unconfigured.
An unverified check lacks evidence. A problem needs attention and takes
precedence over unverified checks.

| Exit code | What to do                                                                                                               |
| --------- | ------------------------------------------------------------------------------------------------------------------------ |
| `0`       | No problem found. An available update alone keeps this exit code.                                                        |
| `1`       | The workspace or data directory could not be resolved. [Check the launch directory](#configuration-and-workspace-trust). |
| `2`       | A check is unverified. Review trust, cold memory or the online conditions below.                                         |
| `3`       | A problem was found. Follow the condition below, correct it and run the check again.                                     |

## Sign-in and models

- **No Kuru sign-in is stored** (`signed_out`). For ChatGPT, run `kuru login`
  and complete the browser flow. If you use the API route, this check can
  be informational. Keep credentials in their own application. See
  [ChatGPT sign-in](./authentication#sign-in-with-chatgpt).
- **Kuru cannot check the sign-in.** The `credential_issue` on the
  `chatgpt_subscription` check identifies an inaccessible credential store.
  For `locked`, unlock the desktop credential store. If it is already
  unlocked on macOS, grant the current executable access. For `denied`, grant
  the current executable access. For `unavailable`, restore the credential
  service in the original user session. For `foreign`, the data directory was
  copied from elsewhere, and for `missing`, the native item was deleted. Run
  `kuru login` to sign in again. For `invalid`, restore the original data
  directory and credential store.
  See [sign-in storage](./authentication#where-your-sign-in-is-kept).
- **The selected API key is missing or unusable** (`route_key_absent`).
  Set the variable for the process that starts Kuru. Check that it contains
  nonblank Unicode text without line breaks. For a key pool, check the first
  variable. Keep keys out of project files and diagnostic messages. See the
  [Responses route](./authentication#use-the-responses-api),
  [Messages route](./authentication#use-anthropic-messages) or the selected
  [named connection](/reference/configuration#named-providers).
- **A keyless server** (`route_key_unneeded`). Kuru will send no authorization
  header to this connection. This finding says nothing about server
  availability. See [Chat Completions](./authentication#use-a-chat-completions-server).
- **Other providers are unchecked.** When several [connections](/reference/configuration#named-providers)
  are configured, `other_providers_unchecked` means Kuru left the others
  alone. Run `kuru --provider NAME doctor` or `kuru --provider NAME auth`
  to check another connection.
- **A model or effort is missing.** `credentials_present` and
  `route_variable_present` establish local presence only. `route_not_selected`
  means the Responses route is inactive. Check the intended provider,
  then use `kuru models` to fetch its live [catalog](./authentication#discover-models-and-effort).
  Choose an advertised identifier. If a compatible chat server has no
  model listing, specify its exact local ID with `--model MODEL_ID`.
  Avoid switching routes to work around a sign-in failure.

## Online checks

Run `kuru doctor --online` to check access to the selected provider's
model catalog and look for a Kuru update. Add `--json` for stable fields.
The two requests are independent. A failure in one leaves the other result
visible. Neither request sends conversation content.

The `provider_catalog` check makes at most one authenticated listing.

- `catalog_accepted` is healthy. Listing succeeded. Use `kuru canary --model MODEL`
  for a ChatGPT inference check. Doctor never tests inference or tools.
- `catalog_rejected` is a problem. The provider denied the listing.
  Check the selected account or API key and its access.
- `catalog_incompatible` is a problem. Check the configured API base and
  the provider's model listing format.
- `catalog_unreachable` is unverified. Check connectivity, rate limits and
  service status before retrying.
- `catalog_needs_refresh` is unverified. Use `kuru models` to let the
  normal route refresh, or sign in again. Doctor leaves credentials unchanged.
- `catalog_skipped` means no provider request was sent. Demo mode has no
  catalog to test. Otherwise inspect the route and [workspace trust](#configuration-and-workspace-trust)
  findings before retrying. Missing credentials can also produce a local problem.

The `release` check reads the latest checksum manifest for this platform.

- `update_current` and `update_available` are healthy. Read
  `release.installed` and `release.latest`. For a newer version,
  `release.command` shows the owning manager's command or the updater syntax.
  Replace `RELEASE_BASE` with the release directory, such as
  `https://github.com/replygirl/kuru/releases/download/vVERSION`, using
  the reported version for `VERSION`. Doctor never installs an update.
- `update_unreachable` and `update_malformed` are unverified. Check
  connectivity or retry when the manifest lists a valid release for this host.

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

The optional `protection` field comes from local metadata. `plain` means
unsealed and `sealed` identifies a protected project. Doctor never asks for
a recovery key or opens a stopped database. A missing field gives no
evidence about protection.

- **Project sealing is incomplete** (`sealing_incomplete`). Keep all memory
  directories and run `kuru memory seal --yes` again. `original_retained`
  means the plaintext predecessor can still be restored. `cleanup_required`
  means the sealed store was published but predecessor removal needs to
  finish. Protect the entire data directory in both cases.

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
