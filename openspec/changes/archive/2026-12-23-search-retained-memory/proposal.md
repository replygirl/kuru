# Proposal

## Why

A person can inspect recent messages by identity, but finding an old decision by its wording can require reading a whole retained history. A part also needs a way to find a relevant past decision without loading other parts' histories or asking a provider to index private text.

## What Changes

- Search one checked store by words at a committed revision, including older rows, typed messages, notes, summaries, episodes, digests and modeled state. Offer explicit personal search independently.
- Return bounded excerpts and checked sources, with filters, sort choices, continuation and a way to reopen a result.
- Add a memory command and a private terminal view. Give a part a search tool where it can already record a note. Recheck the current grant before returning a continued page or selected source.
- Keep search and retrieval local to the memory owner. Write no index and never use the new tool's private output as a public or reusable tool receipt.

## Capabilities

### New Capabilities

- `memory-search` — bounded word matching, owner reads, checked sources, human commands and separate personal search.

### Modified Capabilities

- `peer-cognition` — current-grant search and its private actor continuation.

## Impact

BREAKING for an older private memory service. Advance the client and owner to 2.25. Reuse the existing Dolt schema, revision and message addresses. Add a pinned test dependency for a sealed-text fixture. Affected areas are kuru-memory, kuru-runtime, the terminal app, tool projections, mode baselines, the workspace dependency list and documentation.

## Surfaces

- [x] interactive — search and reopen from the CLI and terminal
- [ ] deploy
- [x] integration — embedded Dolt, the private service and an encrypted fixture
- [x] agent-behavior — a privately scoped memory search tool and deliberate offer updates
