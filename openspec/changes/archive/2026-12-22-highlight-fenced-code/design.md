# Design

## Context

The renderer retains a source byte, row and block state for the active
viewport. Drafts use the same line walker over the most recent 8 KiB.
The wrapper accepts borrowed text and filters terminal controls.

## Goals / Non-Goals

Preserve that borrowing and the current layout rules while adding foreground
colors. See the proposal for scope. Syntax is lexical, with no execution,
diagnostics, symbol lookup or file access.

## Decisions

- Use a small deterministic scanner in the TUI. External grammar bundles add
  native or regex machinery, licensing and startup costs, and their available
  languages vary by engine. Label lookup and language-specific rules run only
  for eligible blocks. The scanner returns borrowed spans and carries compact
  multiline state, so a later diff reader can supply a language independently.
- Check the block and line bounds at the opening, limiting lookahead. The
  settled path needs to establish a closing fence before coloring any line.
  A streaming answer can remain open. A full syntax tree would retain more
  untrusted text and do work for rows that will never be drawn.
- Reuse the source-aware wrapper and save the lexical state with the active
  restart. Measure the draft path separately. Avoid a per-message token cache
  because retained conversations already have a bounded layout cache.
- Resolve token overrides once after base colors and reuse the terminal's
  depth conversion. Detect collisions after conversion because distinct RGB
  values can map to the same classic foreground and background.

## Risks / Trade-offs

- Unusual dialects may be classified approximately → document lexical scope,
  preserve exact source and cover every language and fallback on the drawing path.
- A token boundary can bisect a grapheme → preserve clusters and compare colored
  and plain wrapping, including combining text, emoji and tabs.
- Work on invisible input → exclude counting, finding and disabled color,
  inspect restart cost and compare optimized builds.

## Operational surface

Kuru's existing terminal process selects the theme and depth at startup.
The scanner is compiled for all existing application targets and uses no
host services, ports, workspace configuration files beyond the existing
palette, or credentials. PTY tests use isolated stores and a loopback fixture.

## Integration contract

The TUI consumes the same validated `UiConfig` map from core at the existing
`ui.palette` path. The versioned public JSON Schema accepts exactly the
expanded key set and keeps the RGB pattern. Test the native and published
contracts against the same TOML examples, including unknown names.
