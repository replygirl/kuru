# Design

## Context

A checked ToolHost already owns search, private exclusions and permission decisions. Prompt recall, chips and queued entries share one composer draft. A file picker needs only project names and a transient query.

## Goals / Non-Goals

Preserve typed paths as ordinary text and reuse the established permission boundary. No attachment loader, persistent index, provider request, permanent grant or actor dispatch.

## Decisions

- Keep a names-only traversal beside native search and share checked boundaries. Explicit denies omit names while ask rules still apply to any later actor read.
- Keep the query in the draft. Escape dismisses the list and preserves the literal `@` and following text. Selection replaces only the active query. Provide deterministic ranking and an ignored-files toggle.
- Run bounded indexing on a blocking worker and ignore obsolete results. Avoid an always-running watcher or startup indexing. Rank local names on query edits and leave painting free of filesystem work.
- Delimit the complete path when whitespace or quoting could make its boundary ambiguous. Reuse the editor's checked range operation and byte budget.

## Operational surface

The local terminal and already admitted project root on each native host are sufficient. No new remote connection, secret, process, configuration or release asset. PTYs cover Unix and ConPTY input differences.

## Risks / Trade-offs

Walk order and permissions can vary across hosts. Bound traversal and retained names, make incomplete output visible and sort matching results deterministically. Treat file names as untrusted terminal input. Atomic pastes preserve literal bytes. Native Windows input cannot distinguish pasted and committed text.
