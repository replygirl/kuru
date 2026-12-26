# Design

## Context

The control host already owns turn admission and the private protocol. The terminal has additional local actions, richer rendering, editable drafts and a workspace switch that can require fresh local trust.

## Goals / Non-Goals

A terminal and editor share a single scheduler, cancellation source, review evaluator, session operation boundary and public event stream. Keep the terminal's live typed rendering, local commands, private details and ordinary idle experience. No network server, extra driver, delegated shell command parser, model change or persistent grant to another client.

## Decisions

Use a typed in-process client. Serializing local frames through a child would complicate the lifetime of workspace handles, approval channels and private rendering. Keep the wire adapter for other clients. The same runtime admission object executes turns for either client. A local session operation blocks new admission until the exact selection is known and retires the old endpoint on a switch.

Bind saved drafts to their own control IDs. Edits withdraw only unclaimed entries. Keep the unsent command text in the local composer. Only admitted local input can create local recall history or enter a command parser. A relay's prompt stays ordinary user text, including leading punctuation.

## Risks / Trade-offs

A late settlement or approval can race detachment. Keep accepted work with the host through completion and settle against exact IDs. The authenticated listener must keep serving other clients while the terminal is gone and close on the final departure. Preserve ordinary cleanup and the checked exit dream after the session actually ends.

## Integration contract

Use the existing client rights, review decision channels, per-session native endpoint and project data directory. Kuru's own terminal can review complete manifests and tool requests. Other connections start read-only. Local account operations, command controls and raw tool cards remain private.

## Operational surface

The native Kuru binary publishes the existing per-session private socket or named pipe for the current user. No external listener, deployment, additional executable, key or port is required. The same local handshake, 16-client cap, 64 waiting entries and 512 KiB wire limit apply. Use the terminal to inspect attached IDs and explicitly grant or revoke prompt access. A user can close the terminal while an authorized relay remains attached.
