# Threat model

Kuru separates project data, workspace files, provider routes, and explicit process authority. The boundaries reduce accidental access and unsafe recovery; they do not promise containment against a process running as the user.

## Workspace trust

Automatically discovered repository configuration and instructions are captured and reviewed under the exact-root workspace-trust policy before their configured authority activates. The doctor can parse configuration and inspect the captured trust manifest, but it does not activate hooks, skills, tools, or instructions. Kuru checks a repository-selected API key variable only after approval of the applicable authority. The fixed ChatGPT subscription status remains independent of that repository approval.

Built-in file tools and automatic configuration and prompt discovery exclude Kuru’s private data directory. An approved shell command in the default [unrestricted profile](../reference/tools#shell-profiles) has the user’s normal filesystem and process authority, including access to the private data directory and files outside the workspace.

On macOS and [eligible Linux hosts](../reference/tools#restrictive-profiles-on-linux),
`read-only` and `workspace-write` use native restrictions for
the command and its descendants. Private state, local services and
[protected names](../reference/tools#restrictive-profiles-on-macos)
stay excluded inside writable directories. Check for existing public
hard links before sharing a folder. Approving an unrestricted retry
can repeat changes made before a permission error.

On [Windows](../reference/tools#restrictive-profiles-on-windows), Windows
restricts the shell and its descendants with a less privileged AppContainer.
The initial PowerShell session can ask Kuru for checked file operations.
Programs receive no direct project grant. Keep private files out of locations
shared with restricted Windows apps. If isolation is unavailable, Kuru
refuses the operation. Decline any unrestricted attempt if you need these
protections. A Windows Job alone controls only process lifetime.

## Local data and providers

The operating system account protects the local data directory. [Sealing a project](./memory#seal-project-memory) protects the text in a copied project store and its subsequent native backups when the copy lacks access to the keychain entry and recovery key. Identifiers, timestamps, sizes, kinds and revision relationships remain readable. It does not protect exports, older plaintext copies, preserved SQLite data, personal memory, credentials, diagnostics or caches. Processes running as you, including approved shells, can still access your data and may obtain keys. Chat and notes do not expire automatically. Forget and purge have documented limits and make no secure deletion promise.

A copy of the native [ChatGPT sign-in binding](/guide/authentication#where-your-sign-in-is-kept) contains no tokens. This protects against a copy of Kuru's files once the sign-in has moved. Previous backups and a private file on a host without a credential service can still contain a sign-in. Another process running under your account, including an approved shell command, may be able to request credentials directly from the operating system. A lock, refusal or service failure leaves a native sign-in in place.

Kuru keeps ChatGPT sign-in on the fixed subscription route. Each
[API connection](/reference/configuration#named-providers) uses its own
endpoint and configured key sources. An [ordered key pool](/reference/configuration#ordered-api-keys)
can change which account pays for a request at the same endpoint.

Review [part assignments](/reference/configuration#assign-a-provider-to-a-part)
and [provider chains](/reference/configuration#choose-a-fallback-provider).
A part can send context to a different provider from the session default.
An explicit chain can move a request after a qualifying rejection, subject
to [destination review](/guide/authentication#review-a-destination).
An ambiguous outcome stops the request. During a tool exchange, only
the issuing provider and key can receive the follow-up result.

Plain doctor checks local status. Explicit `--online` checks access to the selected model catalog and reads the latest release manifest. A successful listing leaves inference untested.

## Memory ownership and the bundled engine

Ordinary memory operations use the managed private per-project Dolt service. Doctor performs only bounded structural validation and, when a compatible owner is already published, a read-only local status check. It never elects or starts an owner, provisions or extracts an engine, migrates, or repairs data. A valid cold store can therefore remain unverified until an ordinary memory operation opens it.

Kuru includes a target-specific engine archive and its licenses. The doctor compares the embedded archive's length and digest with its compiled target catalog. It does not attest to the complete executable, publisher identity, filesystem, or platform supply chain. Download checksums detect corruption; choose a release source you trust.
