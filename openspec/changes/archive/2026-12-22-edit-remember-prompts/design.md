# Design

## Context

The current editor owns canonical UTF-8 and projects compact pastes at draw
time. Queued messages get a turn identity only on dispatch. The public
transcript can contain expanded custom commands, retries and scripted turns.
The project memory owner already checks session-attributed message appends.

## Goals / Non-Goals

Preserve those ownership boundaries. Key remapping, external editors, general
conversation search and cross-project recall are separate roadmap items.

## Decisions

- Group changes by action and contiguous word runs, with a count and byte
  bound on prior drafts. Snapshots include chip metadata, cursor and anchor.
  Replaying keystrokes would depend on later completion lists, clipboard
  state or history. Clock-based grouping would depend on input cadence.
- Use existing grapheme and wrapped-row geometry for motion and selection.
  Inverse video distinguishes the range without changing submitted text.
  Keep Ctrl+C and queue controls. Reuse the terminal clipboard writer for
  explicit copy and cut. Refused delivery leaves the selection in place.
- Append plain composer text in its own project namespace after reconciliation
  and before model work on the dispatch worker. The standard session write
  checks ownership. A side file would bypass backup and purge, and mining the
  transcript would lose the original command and mix in scripted input.
- Load one snapshot on entering recall, outside the event loop. Read a bounded
  newest suffix from the indexed namespace with the active session catalog.
  Reuse this bounded material for each query and discard it on exit. Reading
  the database on every key would couple typing to owner availability.
  Reopen recall to see later catalog changes.

## Risks / Trade-offs

- Hidden paste contents → reveal an affected compact chip before editing or
  sending a selection. Preserve original bytes and stored ranges on undo.
- Undo restores more text than the draft and queue allow → preserve their
  shared bound and clear undo at submission and queue replacement.
- A stale response overwrites typing → scope each load to the current recall
  and session and retire it when ownership changes.
- Private history is durable → expose the read limit in the interface and
  describe scope, removal, full memory export, backup and purge in the docs.

## Operational surface

Use the existing managed store, message indexes and active session catalog.
No new schema, native helper, credential, process or storage location.

## Integration contract

The private memory protocol gains a read operation and typed bounded response.
Bump its minor and regenerate its pinned wire fixture. Application writes
already use the checked append path. Terminal editing remains on the existing
event and clipboard interfaces, including native console key transport.
