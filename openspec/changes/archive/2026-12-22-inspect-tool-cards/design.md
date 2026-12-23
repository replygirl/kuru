# Design

## Context

The memory of each card includes a fixed allowance for a checked diff.
Receipts already supply immutable before and after bytes through a bounded
reader. Only the connector can check these bytes and redact the full files.

## Goals / Non-Goals

Keep the display independent of model-facing results, prompt recall, tool
dispatch, public history and private recovery handles. A new page replaces
the current view without retaining an additional pair of snapshots.

## Decisions

- Use the pinned Rust `similar` library for line grouping and fine-grained
  matching. It supports both operations without a separate diff process,
  filesystem authority or another parser. The previous prefix/suffix scan
  could not separate distant edits. Keep input and work bounds, including
  pathological repeated lines and overlong replacement pairs.
- Pass spans of projected text with compact display metadata. A balanced
  overview makes a large removal and its addition visible together. Read
  further detail through the exact receipt on the existing worker. A full
  in-memory history of pages would grow with every expansion.
- Use a bounded projected target when the argument preview could lose it.
  Render external results by their already-redacted shape. Treat unreadable
  or unfamiliar material as data, with no protocol requests or tool retries.
- Use the existing item layout to locate the selected card. Limit automatic
  scrolling to explicit card navigation and preserve the draft and ordinary
  reading position through asynchronous updates.

## Risks / Trade-offs

- A secret opener may be outside the active hunk → redact both full inputs
  before selecting any lines or computing word boundaries.
- A later receipt read may fail → report unavailability, keep results bound
  to session and call identity and ignore obsolete responses.
- Parsing or coloring large previews can slow redraws → bound every page,
  account for text and spans, and check frame costs with large examples.
- Opening a card while a later file operation holds the writer lease
  initially refused the read in a completed PTY frame. The reverse order
  could refuse the write. Use the same checked receipt read for a single
  atomically published, applied record without taking the writer lease.
  Revalidate root, private file handle, project binding and both digests on
  each page. A continuation binds the handle identity, exact operation,
  request fingerprint and both snapshot digests. Mutation, undo and prune
  retain the exclusive lease.

## Operational surface

The terminal consumes the existing runtime feed and local checked receipt
reader. No new process, port, service, credential or installation requirement
is introduced. Unix PTY and Windows ConPTY fixtures use isolated local stores.

## Integration contract

The connector owns line and word comparison and the target selection remains
bound to admitted arguments. The TUI reads only the bounded result or stream
preview. It never follows a result identifier or inspects a current workspace
path. Existing provider and MCP protocols receive identical calls and outputs.
