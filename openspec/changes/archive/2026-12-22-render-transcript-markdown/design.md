# Design

## Context

The transcript cache stores item heights and one restart point. Literal search
returns a byte in the original message. A table row can project those bytes to
several screen rows in a different order. The draft panel receives only a
bounded tail and the terminal backend diffs individual cells.

## Goals / Non-Goals

Keep formatting independent of session storage and terminal I/O. Preserve
bounded page ownership and reserve code-token highlighting for later work.

## Decisions

- Keep a streaming block walker with a resumable line state. A complete document
  tree or wrapped-row cache would duplicate long messages and complicate page
  eviction. Use inline delimiter offsets from the workspace's existing
  pulldown-cmark resolution where markup is present. Whole-document conversion
  would normalize source lines, list numbers and literal text.
- Share wrapping between counting, painting and locating a source byte. Match
  each table cell independently because column wrapping makes a single
  first-to-last byte interval misleading. Use stable column widths from the
  header count and viewport to avoid churn as rows arrive. In stacked mode,
  use one full numbered legend when the source header exceeds 256 bytes.
  Otherwise every small value could force parsing and wrapping an arbitrarily
  large header again, including during height measurement.
- Add only validated links to visible cells after wrapping. Putting raw escape
  sequences in spans would affect measured width and terminal diffing. Decide
  terminal support once at interactive startup and fall back to visible URLs.

## Risks / Trade-offs

- Truncated prefixes can resemble a fresh paragraph or closing fence. Keep
  ambiguous text visible and literal through blank lines, which can also
  occur inside code. A closing fence or settled message restores context.
- A small terminal can make many columns unreadable. Stack labelled entries and
  test width changes against an uninterrupted render.
- Changed link cells can leave stale links. Verify replacement via a real
  backend and keep each emitted link self-contained.

## Operational surface

The installed terminal binary draws existing session and draft data on all
supported native targets. It inspects terminal hints once during interactive
startup. Drawing a link opens no browser, performs no network request and
needs no credentials. There are no services, listeners or infrastructure
changes.
