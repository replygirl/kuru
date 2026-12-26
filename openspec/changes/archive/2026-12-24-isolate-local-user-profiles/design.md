# Design

## Context

Kuru already binds one project store, personal identity, approval set and sign-in to a checked data directory. Separate user settings, prompts and shortcuts use a personal configuration directory. A single launch can subsequently move between sessions and workspaces, and an exit worker may finish after the terminal closes.

## Goals / Non-Goals

Select both roots once before any configuration can request authority. Keep ordinary launches compatible and display the current local user. Preserve workspace configuration, deliberate process authority and existing managed policy. Exclude access control between people with the same operating system account, account migration, locking a profile, remote delivery and changes to model selection.

## Decisions

- Keep `default` at the original paths. Map another validated lowercase name to `kuru.ids/u-NAME` under the chosen data and configuration bases. Separate directory ownership reuses all existing scope checks. Adding user filters to listings would leave shared prompts, services and approvals.
- Keep a checked selector under the personal configuration base with native private publication. A global `--profile NAME` wins for one invocation. A repository key would allow the place being reviewed to pick its reviewer.
- Capture personal paths at startup and carry the resolved name into the launch plan, presentation and document confirmation. Re-reading a mutable selector after a session switch could change a tool's or login's destination.
- Use the platform's existing retained ancestor handles to protect the full storage base from workspace operations while preserving exact private-directory verification. A reservation over the active leaf alone could expose other users' data in workspaces containing the base.

## Risks / Trade-offs

- Path ambiguity or aliases → admit bounded portable names, reject redirected named roots and check explicit configuration paths before reading them.
- Stale preferences → preserve an explicit way to choose the original user and make an unreadable remembered selection visible.
- Confusion between profiles → label the terminal's local user separately from conversation style and learned personal facts. Show active paths in the command report.
- Misplaced confidence in isolation → name shared workspace files, environment variables, user-owned processes and operating system access in the guidance.

## Integration contract

Resolve a local user without opening memory or reading provider credentials. Downstream memory, control, terminal, account and tool boundaries continue receiving one checked state directory. Reuse existing metadata and protocols. Named configurations and preferences stay within the chosen user. The share preview command includes the chosen user and its digest covers that choice.

## Interaction

`kuru profiles` reports the current user. `kuru --profile robin` selects one for this launch. `kuru profiles use robin` records that choice for subsequent starts, and `kuru profiles use default` returns to the existing paths. No prompt is needed to open an existing installation.

## Operational surface

The existing native CLI and terminal run locally on their supported architectures. Profile selection adds no listener, container, service, credential, installation step or memory connection. Existing provider authentication and per-store ownership apply under the selected root. The only new shared write is the user's explicit default choice.
