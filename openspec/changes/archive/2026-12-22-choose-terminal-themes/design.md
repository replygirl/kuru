# Design

## Context

The current invocation snapshot owns user settings, layer provenance and
managed constraints. The TUI consumes the same palette for scene, transcript,
syntax, status and pickers. Crossterm delivers terminal events to one loop.

## Goals / Non-Goals

Reuse these boundaries. A palette has no process, launch or file-selection
authority. Persisting choices, distributing third-party packages and remapping
keys remain outside this change.

## Decisions

- Keep names and checked values in the configuration snapshot. Capture files
  below the user configuration root through the platform directory handles.
  Reopening a name in the picker could apply different bytes or a substituted
  path. A name selects an entry, never a filesystem path.
- Resolve a named base, then the file palette, then ordinary inline overrides.
  Each built-in provides its limited-color mappings. Tokens inherit semantic
  colors so code and tools do not need independent theme branches.
- Route the command through the existing registry and picker. Preserve the
  selected name separately from a highlighted preview. The running harness
  does not need a mutable config update for a purely visual change.
- Draw before asking for background information. Route terminal responses
  through the existing input stream. A second stdin reader could steal keys
  and a synchronous query could prevent startup. Use the existing native
  console boundary where available.

## Risks / Trade-offs

- Unsafe or malformed files → validate directory and file identities,
  limit catalog and entries, redact unrelated values and refuse missing names.
- Ordinary typing mistaken for a report → parse only a bounded response to an
  outstanding request and test non-replies, paste and focus events.
- Busy preview interferes with work → retain the queue and keep review
  decisions above a visual picker.
- Low-color collisions → use explicit role mappings and check actual frames.

## Operational surface

The user may add TOML files in their existing Kuru configuration directory.
No new runtime service, executor, persistent preference or credential.

## Integration contract

Use a nonblocking [OSC 11 background query](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)
on compatible interactive terminals. A missing response leaves the existing
dark palette in place. The public configuration schema validates portable
syntax and the native snapshot resolves installed names.
