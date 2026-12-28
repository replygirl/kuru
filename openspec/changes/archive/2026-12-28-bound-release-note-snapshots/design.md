# Design

## Context

Each guide grew independently. The generator copied all six bodies into one bounded string and stopped before starting the notes tool.

## Goals / Non-Goals

Keep current product guidance available at the selected SHA. Keep the existing model, permissions, command line and independent Markdown output checks.

## Decisions

Use the introduction before the first level-two Markdown heading in each guide. The checked-out pages use ATX headings. Keep a page without that heading intact. This preserves a complete opening for each topic and avoids splitting UTF-8 or spending the budget on the first guide. Increasing the cap would leave the same growth problem.

## Risks / Trade-offs

The introduction can omit an important qualification. Identify the excerpts and tell the tool where to read the exact full source. The global input limit still rejects an oversized introduction or mandatory inventory.

## Operational surface

The existing Ubuntu Release notes worker runs pinned Communiqué 1.5.0 with its existing scoped notes credential and read-only GitHub context. No listener, secret, dependency or service changes. A run pinned to the previous code requires a fresh dispatch after merge.

## Integration contract

Delivery supplies ordinary TOML context and a clean checkout. Communiqué can read a named file with its existing tool interface. Exercise that flow with the pinned binary against a loopback compatible API with a synthetic key. Preserve the complete bounded Markdown result.
