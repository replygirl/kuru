# Design

## Context

The VitePress build already renders Markdown tables, highlighted shell examples and heading IDs. Site search and direct links consume the complete article.

## Goals / Non-Goals

**Goals:** Keep one source for entries and commands, scope each control to its own page and preserve the static article.

**Non-Goals:** No installer execution, OS detection, account state, new search service or changes to the terminal.

## Decisions

- Derive the filter index from the rendered reference on mount. A separate hand-maintained shortcut list would drift. Keep queries in memory and display matches as text or existing rows.
- Use the method sections' first examples in a keyboard-operable chooser. Hiding whole sections would break the article outline and inbound links. Keep the complete sections underneath.
- Mount only where the two controls are used. A global search extension would load code on unrelated pages.

## Risks / Trade-offs

- [Markup changes] → use explicit section boundaries and compare the examples and search results with the built pages.
- [Small screens] → wrap options, constrain long code and test keyboard focus and page width in several browsers.

## Operational surface

The reader opens Commands & shortcuts or Installation & updates in the public guide. Client interactions are page-local. Static HTML remains readable before hydration or without JavaScript.
