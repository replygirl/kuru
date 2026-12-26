# Design

## Context

The checked authentication lease serializes browser and device sign-in, refresh and logout. Late completions compare a private revision or session generation before writing. The existing private JSON file may have been written by an older executable. Choosing a different storage location must preserve every one of those ordering and recovery properties.

## Goals / Non-Goals

- Keep authentication changes independent of API keys, inference routes, MCP and memory. Never read another application's credentials.
- Make the location visible to a user without exposing a credential or changing authority while inspecting.
- Preserve the authority of a previously published sign-in across interrupted migration. A temporary refusal must not move a credential to the file.

## Decisions

- A first sign-in selects the native store when available. A host proven to lack a usable facility may keep the existing private file. Credentials already bound to the native store stay there through lock, refusal, service loss, rotation and restart.
- Bind native addresses to the physical private authentication directory. Use only the part of its identity that survives a restart: the inode number on macOS and Linux, and the volume serial number with the file ID on Windows. A Unix device number can change at each mount, and a binding that included it could lock the user out. A user cannot select another account by copying or editing the marker. Reject changed names or substituted directories on every checked read and publication.
- Under the existing lock, encode the validated record and publish a verified complete native generation. Obtain that exact generation and compare the full decoded record before atomically replacing the old JSON file with an opaque marker. Prior to marker publication the legacy file remains authoritative. Afterward only the native record may supply a credential. Never write a token into any migration file.
- For the very first native publication, start from the existing empty revision tombstone under the checked lock. That nonsecret record gives migration a stable, unpredictable origin even after a crash. Its revision and physical directory identity derive the service account. Reconcile a prior native generation only if its complete decoded record matches the old file. Any other old sign-in remains outside the new account's authority.
- Write native tombstones for sign-outs. Keep the existing revision checks around background refresh and login. Use an observational, nonrepairing read for status and doctor, with before/after manifest checks. A writer reconciles any interrupted generation under the lease before accepting a new effect.
- Avoid ordinary native calls on the explicit API route. Isolate every OS credential access from asynchronous runtime workers while retaining the checked lease for each effect.
- A denied or locked result never permits local replacement or provider traffic. Expose user guidance without raw operating system, token, account or callback details.

A second lock scheme could race existing clients. Reusing the lease preserves their ordering. Storing only a mutable account identifier on disk would allow marker substitution. The checked physical directory participates in the digest so copied data cannot select the old native credential. Updating a token file first would expose credentials even after a successful migration. Checked native publication therefore always precedes a marker replacement.

## Risks / Trade-offs

- Directory identity differs across machines and copied installations. A copied marker cannot re-authorize a native sign-in. Requiring sign-in after moving a directory to a new machine must not destroy another account's native item. Explicit login is therefore the recovery for a copied marker, and for an item that a readable store no longer has. It replaces only the marker it found, starts from a new empty revision and leaves the original item alone. A locked, denied or unavailable store still refuses, because it cannot show that the item is gone.
- Without the device number, a copied directory with the same inode number on another filesystem still matches, as in a block-level clone. That copy opens the same sign-in under its own lease. The generation checks still apply. An ordinary copy receives a new inode number and is refused.
- A process with the same operating system privileges may still be able to ask the OS for the underlying credential. Moving sign-in out of files is not an execution sandbox.
- Existing temporary files from interrupted older writes may contain secrets. Do not remove unrelated files, linked names or files of unknown origin. Preserve authority through checked recovery. Stage only the nonsecret first-use tombstone and marker under a distinct binding prefix. A partial binding cannot be mistaken for a legacy credential or delay the next attempt.

## Migration Plan

The first ordinary subscription operation that needs a credential runs the checked migration under the existing lock. Status and doctor remain observational. Simulate failures before publication, on lost replies and immediately after publication against an isolated keychain and reload via a second process. Keep earlier releases' public commands and sign-in format readable where a private file is still the valid location.

## Interaction contract

No new setting or account prompt appears. After login the CLI and interactive success message name the location. The auth output and doctor use fixed location names. Missing, locked, denied and unavailable native credentials have distinct messages that direct the person to restore access to the originally selected facility or the original data directory. The API-key path remains independent. Native tests run only against a loopback issuer and a dedicated fixture service.

## Integration contract

The connector's authentication manager is the only caller that selects subscription storage or carries token bytes. The existing checked directory and private file lease order publication. A persistent marker binds an opaque service name to the checked directory, without token, account identifier, provider URL or secret metadata. The platform accepts only its fixed Kuru subscription service and exact opaque account. The application receives only status, location and local refusal types. Existing refresh cancellation and post-response settlement surround the entire publication. Test processes use synthetic accounts and a loopback address on an isolated data root.

## Operational surface

The existing executable uses the current operating system user's Keychain, Credential Manager or Secret Service through the checked platform adapter. No new listener, process, setting, user-supplied secret or runtime binary is required. The original loopback callback and device OAuth endpoints remain unchanged. Native acceptance runs in the test user's session with synthetic secrets, a fresh data directory and a loopback-only issuer. The production application has no fixture override.
