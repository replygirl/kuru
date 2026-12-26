# Design

## Context

A directory exclusion retains a checked chain to the selected local user's data. Its path identifies that user's leaf for private operations. The policy that limits a shell must cover the entire enclosing tree. Reconstructing a Linux exclusion from the leaf alone loses this distinction.

## Decisions

Capture both names and the identities of their nearest existing directories from one verified observation. The Linux child reconstructs the exclusion and compares the live reservation to the handoff before accepting commands. It applies the enclosing name to lexical checks as well as the retained tree to handle checks. The macOS profile uses native kernel spellings of the same reservations. A common worker retains both exclusions and scratch until cleanup.

## Integration contract

The launcher and child use the same executable and internal description. No descriptor, authority or SDK option crosses into the command. Keep dispatch before ordinary host parsing and preserve explicit host profile selection. Native fixtures use the same child dispatch as production and only temporary state.

## Operational surface

Use the installed executable on the local host, retaining the existing Linux x86-64 and arm64 restrictions and macOS launch policy. No new listener, credentials, background service, connection limits or installed tool are required. Restricted Windows execution remains unavailable.

## Native fixture

The Linux platform fixture runs its own thread and network controls as descendants of a restricted shell. Only its explicit fixture dispatcher may include that image in the Landlock rules. The normal executable and SDK dispatcher use the same system-image rule with or without fixture support. The command has no setting or argument to select the fixture dispatcher.

## Risks / Trade-offs

A directory becoming present during handoff can force a fresh invocation. Refusing the launch preserves the identity check. The Linux host still needs its existing kernel capabilities. Other hosts do not gain new support.
